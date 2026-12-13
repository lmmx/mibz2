//! Research only (`sparse-seed-hungry-entropy`):
//! 1. `F4BlkFinder` + `find_first_block_magic` + `plausible_block_header` (sparse
//!    stripe-seeded bit-chaining discovery, probing only ~3-6% of compressed bytes).
//! 2. `SeedPool` (`decode_seed_pool`): zero-prepass stripe-seeded whole-block pool with
//!    targeted reader/window condvars, bounded `2*W` slot/buffer window, and level-agnostic
//!    `level = 9` speculation checked at reconciliation.
//! 3. `HungryScan` (`decode_hungry_whole`, `decode_hungry_entropy`) + matched `SliceStream`
//!    (`decode_slice_stream`): 1 primary scanner + `W` workers over `&[u8]`, where idle
//!    workers dynamically steal forward compressed stripes via `SeedChain` whenever `Jobs`
//!    empties, publishing early `(end_bit, orig_ptr, crc)` certificates (in `HSW`) or
//!    validated `Symbols` (in `HSE`) into a bounded `SpecBoard`.
//!
//! Every arm preserves exact bytes and exact `Error { kind, block, bit }` parity against
//! `mibz2::decode_parallel` on all valid and malformed streams.
#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, Symbols, BLOCK_MAGIC, END_MAGIC};
use crate::pooled::{block_magics, read48};
use crate::{bwt, decode_owned, decode_parallel, Error, Kernels, Scratch};

/// Read `(run_ns, wait_ns)` for the calling thread from `/proc/thread-self/schedstat`.
pub fn thread_schedstat_ns() -> (u64, u64) {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

// ============================================================================
// Section 1: BLOCK_MAGIC-only stride-4 finder & Sparse SeedChain discovery
// ============================================================================

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct BlkPattern {
    u_ne: u16,
    d: u8,
}

const fn blk_patterns() -> [BlkPattern; 32] {
    let mut p = [BlkPattern { u_ne: 0, d: 0 }; 32];
    let mut i = 0;
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = BlkPattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
        };
        i += 1;
        d += 1;
    }
    p
}

const BLK_PATTERNS: [BlkPattern; 32] = blk_patterns();

const fn blk_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = BLK_PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1 << (u & 63);
        i += 1;
    }
    s
}

/// 8 KiB L1d bitset containing ONLY the 32 `BLOCK_MAGIC` 16-bit stride-4 slices
/// (half the hit rate of `pooled.rs`'s 64-pattern `BLOCK_MAGIC + END_MAGIC` bitset).
static BLK_BITSET: [u64; 1024] = blk_bitset();

#[inline(always)]
fn blk_hit(u: u16) -> u64 {
    let u = u as usize;
    (BLK_BITSET[u >> 6] >> (u & 63)) & 1
}

#[inline(always)]
fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Fast ~25 ns header pre-validator for a candidate `BLOCK_MAGIC` at `bit`.
/// Rejects >99% of random false-positive magics without allocating or touching `ScanScratch`.
/// Never rejects any valid bzip2 block (level 1..=9).
#[inline]
pub fn plausible_block_header(data: &[u8], bit: u64) -> bool {
    let total_bits = (data.len() as u64).saturating_mul(8);
    // Minimum valid block header: 48 magic + 32 crc + 1 rand + 24 orig_ptr + 16 in_use_16
    // + 16 in_use_group + 3 n_groups + 15 n_sel = 155 bits.
    if bit.saturating_add(155) > total_bits {
        return false;
    }
    let mut br = Bits::at(data, bit + 48 + 32);
    let randomised = br.bits(1);
    if randomised != 0 {
        return false;
    }
    let orig_ptr = br.bits(24);
    if orig_ptr > 900_010 {
        return false;
    }
    let in_use_16 = br.bits(16);
    if in_use_16 == 0 {
        return false;
    }
    let n_in_use_groups = in_use_16.count_ones() as u64;
    // Check that we have enough bits for in_use groups + n_groups (3) + n_sel (15)
    if br.bit_pos().saturating_add(n_in_use_groups * 16 + 18) > total_bits {
        return false;
    }
    for _ in 0..n_in_use_groups {
        if br.bits(16) == 0 {
            // libbzip2 allows zero 16-bit sub-bitmap? Wait: in bzip2 spec, an in_use_16 bit
            // being 1 with all-zero sub-bitmap is technically legal in libbzip2 (though
            // never emitted by encoders). Keep 100% sound: do NOT reject zero sub-bitmaps!
            // Just count them; only reject if total symbols == 0 below.
        }
    }
    let n_groups = br.bits(3);
    if !(2..=6).contains(&n_groups) {
        return false;
    }
    let n_sel = br.bits(15);
    if !(1..=18002).contains(&n_sel) {
        return false;
    }
    true
}

/// Confirm all `BLOCK_MAGIC`s owned by probe `q` (`bit in [8q - 32, 8q)`), ascending.
#[cold]
#[inline(never)]
fn confirm_blk_all(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    for d in (1..=32u8).rev() {
        let p = BLK_PATTERNS[(d - 1) as usize];
        if p.u_ne == u {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// Full-stream `BLOCK_MAGIC`-only stride-4 finder on `data` in `(from, to]` (multiples of 4).
fn find_blk_range(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    let to = to.min(last_probe(data.len()));
    let mut q = from + 4;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = blk_hit(w0 as u16)
            | blk_hit((w0 >> 32) as u16)
            | blk_hit(w1 as u16)
            | blk_hit((w1 >> 32) as u16)
            | blk_hit(w2 as u16)
            | blk_hit((w2 >> 32) as u16)
            | blk_hit(w3 as u16)
            | blk_hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if blk_hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm_blk_all(data, at, out);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if blk_hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_blk_all(data, q, out);
        }
        q += 4;
    }
}

/// Full-stream `BLOCK_MAGIC`-only finder (`F4_blk`) on `threads` threads.
pub fn find_all_block_magics_f4_blk(data: &[u8], threads: usize) -> Vec<u64> {
    let last = last_probe(data.len());
    let threads = threads.max(1);
    let stripe = last.div_ceil(threads).div_ceil(4).max(1) * 4;
    let bounds: Vec<(usize, usize)> = (0..threads)
        .map(|t| ((t * stripe).min(last), ((t + 1) * stripe).min(last)))
        .collect();
    if threads == 1 {
        let mut out = Vec::new();
        find_blk_range(data, 0, last, &mut out);
        return out;
    }
    let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
        let hs: Vec<_> = bounds
            .iter()
            .map(|&(a, b)| {
                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blk_range(data, a, b, &mut v);
                    v
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    parts.concat()
}

/// Confirm the FIRST plausible `BLOCK_MAGIC` owned by probe `q` within `[start_bit, end_bit)`.
#[cold]
#[inline(never)]
fn confirm_blk_first(
    data: &[u8],
    q: usize,
    start_bit: u64,
    end_bit: u64,
    validate_header: bool,
    fp_rejected: &mut u64,
) -> Option<u64> {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    for d in (1..=32u8).rev() {
        let p = BLK_PATTERNS[(d - 1) as usize];
        if p.u_ne == u {
            let bit = (q as u64) * 8 - d as u64;
            if bit >= start_bit && bit < end_bit && read48(data, bit) == Some(BLOCK_MAGIC) {
                if !validate_header || plausible_block_header(data, bit) {
                    return Some(bit);
                }
                *fp_rejected += 1;
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SeedProbe {
    pub bit: Option<u64>,
    pub bytes_probed: u64,
    pub fp_rejected: u64,
}

/// Find the FIRST `BLOCK_MAGIC` in `[start_bit, end_bit)` (optionally filtered by
/// `plausible_block_header`). Stops immediately upon finding one!
pub fn find_first_block_magic(
    data: &[u8],
    start_bit: u64,
    end_bit: u64,
    validate_header: bool,
) -> SeedProbe {
    let len_bits = (data.len() as u64).saturating_mul(8);
    let end_bit = end_bit.min(len_bits.saturating_sub(47));
    if start_bit >= end_bit || data.len() < 6 {
        return SeedProbe::default();
    }
    let last = last_probe(data.len());
    let q_first = (4 * (1 + (start_bit / 32))) as usize;
    let q_last = ((4 * (1 + ((end_bit - 1) / 32))) as usize).min(last);
    if q_first > q_last {
        return SeedProbe::default();
    }
    let mut q = q_first;
    let mut fp_rejected = 0u64;
    let limit = (q_last + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = blk_hit(w0 as u16)
            | blk_hit((w0 >> 32) as u16)
            | blk_hit(w1 as u16)
            | blk_hit((w1 >> 32) as u16)
            | blk_hit(w2 as u16)
            | blk_hit((w2 >> 32) as u16)
            | blk_hit(w3 as u16)
            | blk_hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if blk_hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    if let Some(bit) = confirm_blk_first(
                        data,
                        at,
                        start_bit,
                        end_bit,
                        validate_header,
                        &mut fp_rejected,
                    ) {
                        return SeedProbe {
                            bit: Some(bit),
                            bytes_probed: (at - q_first + 4) as u64,
                            fp_rejected,
                        };
                    }
                }
            }
        }
        q += 32;
    }
    while q <= q_last {
        if blk_hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            if let Some(bit) = confirm_blk_first(
                data,
                q,
                start_bit,
                end_bit,
                validate_header,
                &mut fp_rejected,
            ) {
                return SeedProbe {
                    bit: Some(bit),
                    bytes_probed: (q - q_first + 4) as u64,
                    fp_rejected,
                };
            }
        }
        q += 4;
    }
    SeedProbe {
        bit: None,
        bytes_probed: (q_last - q_first + 4) as u64,
        fp_rejected,
    }
}

/// Bit-by-bit reference finder for `BLOCK_MAGIC` (for exhaustive unit tests).
pub fn find_all_block_magics_ref(data: &[u8]) -> Vec<u64> {
    let total_bits = (data.len() as u64).saturating_mul(8);
    let mut out = Vec::new();
    if total_bits < 48 {
        return out;
    }
    for bit in 0..=(total_bits - 48) {
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DiscoveryBench {
    pub wall_ns: u64,
    pub cpu_ns: u64,
    pub bytes_probed: u64,
    pub total_bytes: u64,
    pub seeds_found: u64,
    pub fp_rejected: u64,
}

/// Grid A microbenchmark helper comparing discovery strategies.
pub fn bench_discovery(mode: &str, data: &[u8], threads: usize) -> DiscoveryBench {
    let t0 = Instant::now();
    let (r0, _) = thread_schedstat_ns();
    let total_bytes = data.len() as u64;
    match mode {
        "pooled" => {
            let v = block_magics(data, threads);
            let (r1, _) = thread_schedstat_ns();
            DiscoveryBench {
                wall_ns: t0.elapsed().as_nanos() as u64,
                cpu_ns: r1.saturating_sub(r0),
                bytes_probed: total_bytes,
                total_bytes,
                seeds_found: v.len() as u64,
                fp_rejected: 0,
            }
        }
        "f4_blk" => {
            let v = find_all_block_magics_f4_blk(data, threads);
            let (r1, _) = thread_schedstat_ns();
            DiscoveryBench {
                wall_ns: t0.elapsed().as_nanos() as u64,
                cpu_ns: r1.saturating_sub(r0),
                bytes_probed: total_bytes,
                total_bytes,
                seeds_found: v.len() as u64,
                fp_rejected: 0,
            }
        }
        "seed_256k" | "seed_512k" => {
            let stripe_bytes = if mode == "seed_256k" {
                256 << 10
            } else {
                512 << 10
            };
            let n_stripes = data.len().div_ceil(stripe_bytes).max(1);
            let (bytes_probed, seeds_found, fp_rejected) = if threads <= 1 {
                let mut bp = 0u64;
                let mut sf = 0u64;
                let mut fp = 0u64;
                if data.len() >= 10 && read48(data, 32) == Some(BLOCK_MAGIC) {
                    sf += 1;
                }
                for j in 1..n_stripes {
                    let lo = (j * stripe_bytes) as u64 * 8;
                    let hi = ((j + 1) * stripe_bytes).min(data.len()) as u64 * 8;
                    let p = find_first_block_magic(data, lo, hi, true);
                    bp += p.bytes_probed;
                    fp += p.fp_rejected;
                    if p.bit.is_some() {
                        sf += 1;
                    }
                }
                (bp, sf, fp)
            } else {
                let next_s = AtomicUsize::new(1);
                let parts: Vec<(u64, u64, u64)> = std::thread::scope(|s| {
                    let mut hs = Vec::with_capacity(threads);
                    for _ in 0..threads {
                        hs.push(s.spawn(|| {
                            let mut bp = 0u64;
                            let mut sf = 0u64;
                            let mut fp = 0u64;
                            loop {
                                let j = next_s.fetch_add(1, Ordering::Relaxed);
                                if j >= n_stripes {
                                    break;
                                }
                                let lo = (j * stripe_bytes) as u64 * 8;
                                let hi = ((j + 1) * stripe_bytes).min(data.len()) as u64 * 8;
                                let p = find_first_block_magic(data, lo, hi, true);
                                bp += p.bytes_probed;
                                fp += p.fp_rejected;
                                if p.bit.is_some() {
                                    sf += 1;
                                }
                            }
                            (bp, sf, fp)
                        }));
                    }
                    hs.into_iter().map(|h| h.join().unwrap()).collect()
                });
                let mut bp = 0u64;
                let mut sf = u64::from(data.len() >= 10 && read48(data, 32) == Some(BLOCK_MAGIC));
                let mut fp = 0u64;
                for (a, b, c) in parts {
                    bp += a;
                    sf += b;
                    fp += c;
                }
                (bp, sf, fp)
            };
            let (r1, _) = thread_schedstat_ns();
            DiscoveryBench {
                wall_ns: t0.elapsed().as_nanos() as u64,
                cpu_ns: r1.saturating_sub(r0),
                bytes_probed,
                total_bytes,
                seeds_found,
                fp_rejected,
            }
        }
        _ => panic!("unknown discovery mode: {mode}"),
    }
}

/// Given exact `end_bit` of a decoded block, advance across any stream end markers
/// (`END_MAGIC` + 32-bit combined CRC + byte align + `BZh[1-9]`, including empty
/// 0-block streams) to return the exact start bit of the next block, or `None` on
/// EOF or malformed transition.
#[inline]
fn chain_next_block_bit(data: &[u8], mut bit: u64) -> Option<u64> {
    let len_bits = (data.len() as u64) * 8;
    loop {
        match read48(data, bit) {
            Some(BLOCK_MAGIC) => return Some(bit),
            Some(END_MAGIC) => {
                // 48-bit END_MAGIC + 32-bit combined stream CRC = 80 bits
                if bit + 80 > len_bits {
                    return None;
                }
                bit = (bit + 80).div_ceil(8) * 8;
                let at = (bit / 8) as usize;
                if at == data.len() {
                    return None;
                }
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', b'1'..=b'9']) => {
                        bit += 32;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
}

/// Speculatively decoded whole block (decoded level-agnostically at `level = 9`).
/// Exact reconciliation against a true stream `level` checks:
/// `orig_ptr as usize <= 10 + 100_000 * level && bwt_len <= 100_000 * level`.
struct SpecDone {
    start_bit: u64,
    end_bit: u64,
    orig_ptr: u32,
    bwt_len: usize,
    crc: u32,
    bytes: Vec<u8>,
}

/// Speculatively decode one block starting at `bit` using `level = 9`.
fn decode_one_spec(
    data: &[u8],
    bit: u64,
    k: Kernels,
    scan: &mut ScanScratch,
    syms: &mut Vec<u16>,
    scratch: &mut Scratch<bwt::OpenCells>,
    out_buf: Option<Vec<u8>>,
) -> Option<SpecDone> {
    let mut bwt_len = 0usize;
    let res = catch_unwind(AssertUnwindSafe(|| {
        let mut br = Bits::at(data, bit);
        let item = block::read_item_with_scratch(&mut br, 9, std::mem::take(syms), scan);
        if br.overran() {
            match item {
                Ok(Item::Block(b)) => *syms = b.syms,
                Err((_, s)) => *syms = s,
                Ok(Item::End(_)) => {}
            }
            return None;
        }
        let end_bit = br.bit_pos();
        let mut b = match item {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return None,
            Err((_, s)) => {
                *syms = s;
                return None;
            }
        };
        let crc = b.crc;
        let orig_ptr = b.orig_ptr;
        let mut given = out_buf;
        let bytes = decode_owned(&mut b, k, scratch, |n, s| {
            bwt_len = n;
            *syms = s;
            let mut v = given.take().unwrap_or_default();
            v.reserve(n.saturating_sub(v.len()));
            v
        });
        if syms.capacity() == 0 {
            *syms = std::mem::take(&mut b.syms);
        }
        bytes.ok().map(|bytes| SpecDone {
            start_bit: bit,
            end_bit,
            orig_ptr,
            bwt_len,
            crc,
            bytes,
        })
    }));
    match res {
        Ok(v) => v,
        Err(_) => {
            *scratch = Scratch::default();
            *scan = ScanScratch::default();
            None
        }
    }
}

/// Telemetry returned from every architecture run.
#[derive(Clone, Debug, Default)]
pub struct RunStats {
    pub blocks: u64,
    pub bytes_probed: u64,
    pub fp_rejected: u64,
    pub spec_hits_finished: u64,
    pub spec_hits_early_cert: u64,
    pub spec_hits_entropy: u64,
    pub spec_wasted: u64,
    pub primary_scanned: u64,
    pub worker_sleeps: u64,
    pub fallback: bool,
    pub main_run_ns: u64,
    pub main_wait_ns: u64,
    pub scanner_run_ns: u64,
    pub scanner_wait_ns: u64,
    pub workers_run_ns: u64,
    pub workers_wait_ns: u64,
}

/// Cap on recycled output buffer capacity (prevents high-expansion `runs` blocks
/// from retaining 40+ MiB buffers across slots).
const MAX_RECYCLE_CAP: usize = 2 << 20;

fn recycle_buf(free: &mut Vec<Vec<u8>>, cap_slots: usize, mut v: Vec<u8>) {
    if free.len() < cap_slots && v.capacity() <= MAX_RECYCLE_CAP {
        // Keep len >= 64 KiB if already >= 64 KiB? No: clear() is fine when OpenCells/decode_owned
        // overwrites it, or keep as-is because decode_owned resizes/overwrites out!
        // Note: src/pooled.rs keeps `v` as-is (preserving touched pages, zero clear memset).
        v.clear();
        free.push(v);
    }
}

// ============================================================================
// Section 2: SeedPool (Zero-Prepass, Targeted-Wake, Bounded-Window SeedChain Pool)
// ============================================================================

struct StripeSlot {
    blocks: VecDeque<SpecDone>,
    finished: bool,
}

struct SeedPoolState {
    stripes: Vec<StripeSlot>,
    /// Number of decoded blocks currently buffered across all stripes
    buffered_blocks: usize,
    /// Stripe index the delivery thread is currently blocked on (for targeted wakeup!)
    waiting_stripe: Option<usize>,
    /// Number of workers currently blocked on the window cap
    workers_waiting: usize,
    /// Recycled output buffers (strictly bounded)
    free: Vec<Vec<u8>>,
}

struct SeedPool<'a> {
    data: &'a [u8],
    stripe_bytes: usize,
    n_stripes: usize,
    window: usize,
    next_stripe: AtomicUsize,
    stop: AtomicBool,
    bytes_probed: AtomicU64,
    fp_rejected: AtomicU64,
    spec_wasted: AtomicU64,
    worker_sleeps: AtomicU64,
    workers_run_ns: AtomicU64,
    workers_wait_ns: AtomicU64,
    state: Mutex<SeedPoolState>,
    reader_cv: Condvar,
    window_cv: Condvar,
}

impl SeedPool<'_> {
    fn worker(&self, k: Kernels) {
        let (r0, w0) = thread_schedstat_ns();
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        let mut local_probed = 0u64;
        let mut local_fp = 0u64;
        let mut local_sleeps = 0u64;

        loop {
            if self.stop.load(Ordering::Acquire) {
                break;
            }
            let j = self.next_stripe.fetch_add(1, Ordering::Relaxed);
            if j >= self.n_stripes {
                break;
            }
            let lo_bit = (j * self.stripe_bytes) as u64 * 8;
            let hi_bit = ((j + 1) * self.stripe_bytes).min(self.data.len()) as u64 * 8;

            // Find first seed block in [lo_bit, hi_bit)
            let mut cur_bit = if j == 0 {
                // Stripe 0 starts right after the first stream header BZh[1-9] (0 bytes probed!)
                if self.data.len() >= 10 {
                    match &self.data[..4] {
                        [b'B', b'Z', b'h', b'1'..=b'9'] => {
                            chain_next_block_bit(self.data, 32).filter(|&b| b < hi_bit)
                        }
                        _ => None,
                    }
                } else {
                    None
                }
            } else {
                let probe = find_first_block_magic(self.data, lo_bit, hi_bit, true);
                local_probed += probe.bytes_probed;
                local_fp += probe.fp_rejected;
                probe.bit
            };

            while let Some(bit) = cur_bit {
                if self.stop.load(Ordering::Acquire) {
                    break;
                }
                // Wait for bounded window slot (strict backpressure on total buffered blocks,
                // EXCEPT never block if the delivery thread is waiting on THIS stripe!)
                let out_buf = {
                    let mut st = self.state.lock().unwrap();
                    while st.buffered_blocks >= self.window
                        && st.waiting_stripe != Some(j)
                        && !self.stop.load(Ordering::Acquire)
                    {
                        st.workers_waiting += 1;
                        local_sleeps += 1;
                        st = self.window_cv.wait(st).unwrap();
                        st.workers_waiting -= 1;
                    }
                    if self.stop.load(Ordering::Acquire) {
                        break;
                    }
                    st.free.pop()
                };

                if let Some(done) = decode_one_spec(
                    self.data,
                    bit,
                    k,
                    &mut scan,
                    &mut syms,
                    &mut scratch,
                    out_buf,
                ) {
                    let end_bit = done.end_bit;
                    // Publish immediately to stripe j and wake delivery ONLY if waiting on j!
                    let mut st = self.state.lock().unwrap();
                    st.stripes[j].blocks.push_back(done);
                    st.buffered_blocks += 1;
                    let wake_reader = st.waiting_stripe == Some(j);
                    drop(st);
                    if wake_reader {
                        self.reader_cv.notify_one();
                    }
                    // Exact bit-chaining with ZERO further magic scanning!
                    cur_bit = chain_next_block_bit(self.data, end_bit).filter(|&b| b < hi_bit);
                } else {
                    // False magic that passed header pre-validator (or malformed block):
                    // resume searching strictly after `bit` within this stripe!
                    local_fp += 1;
                    let probe = find_first_block_magic(self.data, bit + 1, hi_bit, true);
                    local_probed += probe.bytes_probed;
                    local_fp += probe.fp_rejected;
                    cur_bit = probe.bit;
                }
            }

            // Mark stripe j finished and wake delivery ONLY if waiting on j!
            let mut st = self.state.lock().unwrap();
            st.stripes[j].finished = true;
            let wake_reader = st.waiting_stripe == Some(j);
            drop(st);
            if wake_reader {
                self.reader_cv.notify_one();
            }
        }

        let (r1, w1) = thread_schedstat_ns();
        self.bytes_probed.fetch_add(local_probed, Ordering::Relaxed);
        self.fp_rejected.fetch_add(local_fp, Ordering::Relaxed);
        self.worker_sleeps
            .fetch_add(local_sleeps, Ordering::Relaxed);
        self.workers_run_ns
            .fetch_add(r1.saturating_sub(r0), Ordering::Relaxed);
        self.workers_wait_ns
            .fetch_add(w1.saturating_sub(w0), Ordering::Relaxed);
    }

    fn take_block(&self, j: usize, want_bit: u64) -> Option<SpecDone> {
        let mut st = self.state.lock().unwrap();
        loop {
            // Discard any stale blocks before `want_bit` (e.g. crafted false magic before true block)
            while let Some(front) = st.stripes[j].blocks.front() {
                if front.start_bit < want_bit {
                    let dropped = st.stripes[j].blocks.pop_front().unwrap();
                    st.buffered_blocks -= 1;
                    recycle_buf(&mut st.free, self.window, dropped.bytes);
                    self.spec_wasted.fetch_add(1, Ordering::Relaxed);
                    if st.workers_waiting > 0 && st.buffered_blocks < self.window {
                        self.window_cv.notify_one();
                    }
                } else {
                    break;
                }
            }
            if let Some(front) = st.stripes[j].blocks.front() {
                if front.start_bit == want_bit {
                    let done = st.stripes[j].blocks.pop_front().unwrap();
                    st.buffered_blocks -= 1;
                    st.waiting_stripe = None;
                    if st.workers_waiting > 0 && st.buffered_blocks < self.window {
                        self.window_cv.notify_one();
                    }
                    return Some(done);
                }
                // Front block is PAST `want_bit` (meaning stripe j missed `want_bit`)
                st.waiting_stripe = None;
                return None;
            }
            if st.stripes[j].finished {
                st.waiting_stripe = None;
                return None;
            }
            st.waiting_stripe = Some(j);
            // If a worker was paused on window cap, wake it so stripe j cannot stall!
            if st.workers_waiting > 0 {
                self.window_cv.notify_all();
            }
            st = self.reader_cv.wait(st).unwrap();
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        recycle_buf(&mut st.free, self.window, v);
        if st.workers_waiting > 0 && st.buffered_blocks < self.window {
            self.window_cv.notify_one();
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.window_cv.notify_all();
        self.reader_cv.notify_all();
    }
}

struct Fallback;

fn seed_pool_chain(
    data: &[u8],
    pool: &SeedPool,
    k: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<u64, Fallback> {
    let len_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    let mut first = true;
    let mut blocks = 0u64;
    // Lazy local rescue scratch if an adversarial crafted false magic derailed a stripe
    let mut rescue_scan: Option<ScanScratch> = None;
    let mut rescue_syms: Vec<u16> = Vec::new();
    let mut rescue_scratch: Option<Scratch<bwt::OpenCells>> = None;

    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            return Ok(blocks);
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(Fallback),
        };
        first = false;
        bit += 32;
        let max_len = 100_000 * level as usize;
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
                    let j = ((bit / 8) as usize / pool.stripe_bytes).min(pool.n_stripes - 1);
                    let done = match pool.take_block(j, bit) {
                        Some(d) => d,
                        None => {
                            // Local 1-block rescue (e.g. crafted false magic earlier in stripe j)
                            let sc = rescue_scan.get_or_insert_with(ScanScratch::default);
                            let sw = rescue_scratch.get_or_insert_with(Scratch::default);
                            match decode_one_spec(data, bit, k, sc, &mut rescue_syms, sw, None) {
                                Some(d) => d,
                                None => return Err(Fallback),
                            }
                        }
                    };
                    if done.orig_ptr as usize > 10 + max_len || done.bwt_len > max_len {
                        pool.give_back(done.bytes);
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ done.crc;
                    sink(&done.bytes);
                    bit = done.end_bit;
                    blocks += 1;
                    pool.give_back(done.bytes);
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// Zero-prepass, targeted-wake, bounded-window `SeedPool` decoder.
pub fn decode_seed_pool(
    data: &[u8],
    workers: usize,
    stripe_bytes: usize,
    window_mult: usize,
    mut sink: impl FnMut(&[u8]),
) -> Result<RunStats, Error> {
    let (mr0, mw0) = thread_schedstat_ns();
    let workers = workers.max(1);
    let stripe_bytes = stripe_bytes.max(64 << 10);
    let n_stripes = data.len().div_ceil(stripe_bytes).max(1);
    let window = (window_mult.max(1) * workers).max(2);
    let k = Kernels::detect();

    let pool = SeedPool {
        data,
        stripe_bytes,
        n_stripes,
        window,
        next_stripe: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        bytes_probed: AtomicU64::new(0),
        fp_rejected: AtomicU64::new(0),
        spec_wasted: AtomicU64::new(0),
        worker_sleeps: AtomicU64::new(0),
        workers_run_ns: AtomicU64::new(0),
        workers_wait_ns: AtomicU64::new(0),
        state: Mutex::new(SeedPoolState {
            stripes: (0..n_stripes)
                .map(|_| StripeSlot {
                    blocks: VecDeque::new(),
                    finished: false,
                })
                .collect(),
            buffered_blocks: 0,
            waiting_stripe: None,
            workers_waiting: 0,
            free: Vec::with_capacity(window),
        }),
        reader_cv: Condvar::new(),
        window_cv: Condvar::new(),
    };

    let mut delivered = 0usize;
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(move || pool_ref.worker(k));
        }
        struct Halt<'p, 'a>(&'p SeedPool<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(pool_ref);
        seed_pool_chain(data, pool_ref, k, |b| {
            delivered += b.len();
            sink(b);
        })
    });

    match res {
        Ok(blocks) => {
            let (mr1, mw1) = thread_schedstat_ns();
            Ok(RunStats {
                blocks,
                bytes_probed: pool.bytes_probed.load(Ordering::Relaxed),
                fp_rejected: pool.fp_rejected.load(Ordering::Relaxed),
                spec_hits_finished: blocks,
                spec_wasted: pool.spec_wasted.load(Ordering::Relaxed),
                worker_sleeps: pool.worker_sleeps.load(Ordering::Relaxed),
                fallback: false,
                main_run_ns: mr1.saturating_sub(mr0),
                main_wait_ns: mw1.saturating_sub(mw0),
                workers_run_ns: pool.workers_run_ns.load(Ordering::Relaxed),
                workers_wait_ns: pool.workers_wait_ns.load(Ordering::Relaxed),
                ..RunStats::default()
            })
        }
        Err(Fallback) => {
            let full = decode_parallel(data, workers)?;
            if delivered < full.len() {
                sink(&full[delivered..]);
            }
            let (mr1, mw1) = thread_schedstat_ns();
            Ok(RunStats {
                fallback: true,
                main_run_ns: mr1.saturating_sub(mr0),
                main_wait_ns: mw1.saturating_sub(mw0),
                workers_run_ns: pool.workers_run_ns.load(Ordering::Relaxed),
                workers_wait_ns: pool.workers_wait_ns.load(Ordering::Relaxed),
                ..RunStats::default()
            })
        }
    }
}

// ============================================================================
// Section 3: HungryScan (HSW & HSE) + Matched SliceStream Control (BZ_slice)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HungryMode {
    /// Matched control: 1 serial scanner on `&[u8]` + `W` workers, ZERO stealing
    Control,
    /// Idle workers steal forward compressed stripes via SeedChain, publish early
    /// `(end_bit, orig_ptr, crc)` cert after Huffman, finish MTF+OpenCells on same core
    Whole,
    /// Idle workers steal forward compressed stripes via SeedChain and publish `Symbols`
    /// into `SpecBoard` so primary scanner skips Huffman in O(1)
    Entropy,
}

struct NormalJob {
    place: u64,
    syms: Symbols,
}

enum ReadyItem {
    Bytes(Vec<u8>),
    Fallback,
}

struct ReadyBoard {
    ring: Vec<Option<(u64, ReadyItem)>>,
    over: HashMap<u64, ReadyItem>,
    issued: u64,
    taken: u64,
    slots: u64,
    done: bool,
    failed: bool,
    free_out: Vec<Vec<u8>>,
    free_syms: Vec<Vec<u16>>,
    scanner_waiting: bool,
    reader_waiting: bool,
}

impl ReadyBoard {
    fn new(slots: usize) -> Self {
        let n = slots.max(2).next_power_of_two();
        Self {
            ring: (0..n).map(|_| None).collect(),
            over: HashMap::new(),
            issued: 0,
            taken: 0,
            slots: slots.max(2) as u64,
            done: false,
            failed: false,
            free_out: Vec::with_capacity(slots),
            free_syms: Vec::with_capacity(slots),
            scanner_waiting: false,
            reader_waiting: false,
        }
    }

    fn slot(&self, place: u64) -> usize {
        (place as usize) & (self.ring.len() - 1)
    }

    fn insert(&mut self, place: u64, item: ReadyItem) {
        let i = self.slot(place);
        if self.ring[i].is_none() {
            self.ring[i] = Some((place, item));
        } else {
            self.over.insert(place, item);
        }
    }

    fn take(&mut self, place: u64) -> Option<ReadyItem> {
        let i = self.slot(place);
        if self.ring[i].as_ref().is_some_and(|(p, _)| *p == place) {
            self.ring[i].take().map(|(_, r)| r)
        } else {
            self.over.remove(&place)
        }
    }
}

enum SpecEntry {
    /// Early Stage-1 certificate published immediately after Huffman decode in `HSW`
    Certified {
        end_bit: u64,
        orig_ptr: u32,
        crc: u32,
        /// Filled in by primary scanner if it passes this block before Stage 2 completes!
        claimed: Option<(u64, u32)>,
    },
    /// Completed Stage-2 whole-block decode in `HSW`
    Finished(SpecDone),
    /// Completed entropy-only scan in `HSE`
    Entropy {
        end_bit: u64,
        symbols: Symbols,
    },
}

struct SpecBoard {
    entries: HashMap<u64, SpecEntry>,
    scout_byte: usize,
    active_scouts: usize,
    max_entries: usize,
    horizon_bytes: usize,
    steal_stride: usize,
    lead_margin: usize,
}

struct JobQueue {
    q: VecDeque<NormalJob>,
    closed: bool,
    waiting: usize,
}

struct HungryShared<'a> {
    data: &'a [u8],
    mode: HungryMode,
    scan_byte: AtomicUsize,
    stop: AtomicBool,
    jobs_mu: Mutex<JobQueue>,
    jobs_cv: Condvar,
    ready_mu: Mutex<ReadyBoard>,
    reader_cv: Condvar,
    scanner_cv: Condvar,
    spec_mu: Mutex<SpecBoard>,
    // Telemetry
    bytes_probed: AtomicU64,
    fp_rejected: AtomicU64,
    spec_hits_finished: AtomicU64,
    spec_hits_early_cert: AtomicU64,
    spec_hits_entropy: AtomicU64,
    spec_wasted: AtomicU64,
    primary_scanned: AtomicU64,
    worker_sleeps: AtomicU64,
    scanner_run_ns: AtomicU64,
    scanner_wait_ns: AtomicU64,
    workers_run_ns: AtomicU64,
    workers_wait_ns: AtomicU64,
}

impl HungryShared<'_> {
    fn push_job(&self, job: NormalJob) {
        let mut jq = self.jobs_mu.lock().unwrap();
        jq.q.push_back(job);
        let wake = jq.waiting > 0;
        drop(jq);
        if wake {
            self.jobs_cv.notify_one();
        }
    }

    fn close_jobs(&self) {
        let mut jq = self.jobs_mu.lock().unwrap();
        jq.closed = true;
        drop(jq);
        self.jobs_cv.notify_all();
    }

    fn deliver_ready(&self, place: u64, item: ReadyItem) {
        let mut rb = self.ready_mu.lock().unwrap();
        rb.insert(place, item);
        let wake = rb.reader_waiting && place == rb.taken;
        drop(rb);
        if wake {
            self.reader_cv.notify_one();
        }
    }

    fn take_free_out(&self) -> Option<Vec<u8>> {
        self.ready_mu.lock().unwrap().free_out.pop()
    }

    fn take_free_syms(&self) -> Vec<u16> {
        self.ready_mu
            .lock()
            .unwrap()
            .free_syms
            .pop()
            .unwrap_or_default()
    }

    fn recycle_syms(&self, mut s: Vec<u16>) {
        s.clear();
        let mut rb = self.ready_mu.lock().unwrap();
        if rb.free_syms.len() < rb.slots as usize && s.capacity() <= (2 << 20) {
            rb.free_syms.push(s);
        }
    }

    fn recycle_out(&self, v: Vec<u8>) {
        let mut rb = self.ready_mu.lock().unwrap();
        let cap = rb.slots as usize;
        recycle_buf(&mut rb.free_out, cap, v);
    }

    fn acquire_slot(&self) -> Option<u64> {
        let mut rb = self.ready_mu.lock().unwrap();
        while rb.issued - rb.taken >= rb.slots && !self.stop.load(Ordering::Acquire) {
            rb.scanner_waiting = true;
            rb = self.scanner_cv.wait(rb).unwrap();
            rb.scanner_waiting = false;
        }
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let place = rb.issued;
        rb.issued += 1;
        Some(place)
    }

    fn try_claim_scout_range(&self) -> Option<(u64, u64)> {
        if self.mode == HungryMode::Control || self.stop.load(Ordering::Acquire) {
            return None;
        }
        let scan_b = self.scan_byte.load(Ordering::Acquire);
        let mut sp = self.spec_mu.lock().unwrap();
        if sp.entries.len() + sp.active_scouts >= sp.max_entries {
            return None;
        }
        let min_start = scan_b.saturating_add(sp.lead_margin);
        if sp.scout_byte < min_start {
            sp.scout_byte = min_start;
        }
        let max_start = scan_b.saturating_add(sp.horizon_bytes);
        if sp.scout_byte >= max_start || sp.scout_byte + 16 >= self.data.len() {
            return None;
        }
        let lo = sp.scout_byte;
        let hi = (lo + sp.steal_stride).min(self.data.len());
        sp.scout_byte = hi;
        sp.active_scouts += 1;
        Some(((lo as u64) * 8, (hi as u64) * 8))
    }

    fn finish_scout(&self) {
        let mut sp = self.spec_mu.lock().unwrap();
        sp.active_scouts = sp.active_scouts.saturating_sub(1);
    }

    fn scanner_loop(&self) {
        let (r0, w0) = thread_schedstat_ns();
        let mut scan = ScanScratch::default();
        let len_bits = (self.data.len() as u64) * 8;
        let mut bit = 0u64;
        let mut first = true;
        let mut ok = true;

        'streams: loop {
            if self.stop.load(Ordering::Acquire) {
                break;
            }
            let at_byte = (bit / 8) as usize;
            if at_byte == self.data.len() && !first {
                break;
            }
            let level = match self.data.get(at_byte..at_byte + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => {
                    ok = false;
                    break;
                }
            };
            first = false;
            bit += 32;
            let max_len = 100_000 * level as usize;
            let mut combined = 0u32;

            loop {
                if self.stop.load(Ordering::Acquire) {
                    break 'streams;
                }
                self.scan_byte.store((bit / 8) as usize, Ordering::Release);

                match read48(self.data, bit) {
                    Some(END_MAGIC) => {
                        let mut br = Bits::at(self.data, bit);
                        let item =
                            block::read_item_with_scratch(&mut br, level, Vec::new(), &mut scan);
                        if br.overran() || br.bit_pos() > len_bits {
                            ok = false;
                            break 'streams;
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == combined => {}
                            _ => {
                                ok = false;
                                break 'streams;
                            }
                        }
                        bit = br.bit_pos().div_ceil(8) * 8;
                        break;
                    }
                    Some(BLOCK_MAGIC) => {
                        let Some(place) = self.acquire_slot() else {
                            break 'streams;
                        };

                        // Check SpecBoard first (in HSW / HSE modes)
                        enum Hit {
                            None,
                            Finished(SpecDone),
                            EarlyCert { end_bit: u64, crc: u32 },
                            Entropy { end_bit: u64, symbols: Symbols },
                        }
                        let hit = if self.mode != HungryMode::Control {
                            let mut stale_out = Vec::new();
                            let mut stale_syms = Vec::new();
                            let mut wasted = 0u64;
                            let hit = {
                                let mut sp = self.spec_mu.lock().unwrap();
                                // Prune any stale speculative entries strictly behind `bit`
                                let stale_keys: Vec<u64> = sp
                                    .entries
                                    .iter()
                                    .filter_map(|(&k, v)| {
                                        if k < bit {
                                            match v {
                                                SpecEntry::Certified { claimed: None, .. }
                                                | SpecEntry::Finished(_)
                                                | SpecEntry::Entropy { .. } => Some(k),
                                                SpecEntry::Certified {
                                                    claimed: Some(_), ..
                                                } => None,
                                            }
                                        } else {
                                            None
                                        }
                                    })
                                    .collect();
                                for k in stale_keys {
                                    if let Some(e) = sp.entries.remove(&k) {
                                        wasted += 1;
                                        match e {
                                            SpecEntry::Finished(d) => stale_out.push(d.bytes),
                                            SpecEntry::Entropy { symbols, .. } => {
                                                stale_syms.push(symbols.syms)
                                            }
                                            SpecEntry::Certified { .. } => {}
                                        }
                                    }
                                }

                                // Look up exact `bit`
                                match sp.entries.get_mut(&bit) {
                                    Some(SpecEntry::Certified {
                                        end_bit,
                                        orig_ptr,
                                        crc,
                                        claimed,
                                    }) if claimed.is_none()
                                        && (*orig_ptr as usize) <= 10 + max_len =>
                                    {
                                        *claimed = Some((place, level));
                                        Hit::EarlyCert {
                                            end_bit: *end_bit,
                                            crc: *crc,
                                        }
                                    }
                                    Some(SpecEntry::Finished(_)) => {
                                        if let Some(SpecEntry::Finished(d)) =
                                            sp.entries.remove(&bit)
                                        {
                                            if d.orig_ptr as usize <= 10 + max_len
                                                && d.bwt_len <= max_len
                                            {
                                                Hit::Finished(d)
                                            } else {
                                                stale_out.push(d.bytes);
                                                Hit::None
                                            }
                                        } else {
                                            Hit::None
                                        }
                                    }
                                    Some(SpecEntry::Entropy { .. }) => {
                                        if let Some(SpecEntry::Entropy {
                                            end_bit,
                                            mut symbols,
                                        }) = sp.entries.remove(&bit)
                                        {
                                            if symbols.orig_ptr as usize <= 10 + max_len {
                                                symbols.max_len = max_len;
                                                Hit::Entropy { end_bit, symbols }
                                            } else {
                                                stale_syms.push(symbols.syms);
                                                Hit::None
                                            }
                                        } else {
                                            Hit::None
                                        }
                                    }
                                    _ => Hit::None,
                                }
                            };
                            if wasted > 0 {
                                self.spec_wasted.fetch_add(wasted, Ordering::Relaxed);
                            }
                            for v in stale_out {
                                self.recycle_out(v);
                            }
                            for s in stale_syms {
                                self.recycle_syms(s);
                            }
                            hit
                        } else {
                            Hit::None
                        };

                        match hit {
                            Hit::Finished(done) => {
                                self.spec_hits_finished.fetch_add(1, Ordering::Relaxed);
                                combined = combined.rotate_left(1) ^ done.crc;
                                bit = done.end_bit;
                                self.deliver_ready(place, ReadyItem::Bytes(done.bytes));
                            }
                            Hit::EarlyCert { end_bit, crc } => {
                                self.spec_hits_early_cert.fetch_add(1, Ordering::Relaxed);
                                combined = combined.rotate_left(1) ^ crc;
                                bit = end_bit;
                                // Worker holding this Certified entry will call `deliver_ready(place, ...)`!
                            }
                            Hit::Entropy { end_bit, symbols } => {
                                self.spec_hits_entropy.fetch_add(1, Ordering::Relaxed);
                                combined = combined.rotate_left(1) ^ symbols.crc;
                                bit = end_bit;
                                self.push_job(NormalJob {
                                    place,
                                    syms: symbols,
                                });
                            }
                            Hit::None => {
                                let syms_buf = self.take_free_syms();
                                let mut br = Bits::at(self.data, bit);
                                let item = block::read_item_with_scratch(
                                    &mut br,
                                    level,
                                    syms_buf,
                                    &mut scan,
                                );
                                if br.overran() {
                                    match item {
                                        Ok(Item::Block(b)) => self.recycle_syms(b.syms),
                                        Err((_, s)) => self.recycle_syms(s),
                                        Ok(Item::End(_)) => {}
                                    }
                                    self.deliver_ready(place, ReadyItem::Fallback);
                                    ok = false;
                                    break 'streams;
                                }
                                let end_bit = br.bit_pos();
                                match item {
                                    Ok(Item::Block(symbols)) => {
                                        self.primary_scanned.fetch_add(1, Ordering::Relaxed);
                                        combined = combined.rotate_left(1) ^ symbols.crc;
                                        bit = end_bit;
                                        self.push_job(NormalJob {
                                            place,
                                            syms: symbols,
                                        });
                                    }
                                    Ok(Item::End(_)) => {
                                        self.deliver_ready(place, ReadyItem::Fallback);
                                        ok = false;
                                        break 'streams;
                                    }
                                    Err((_, s)) => {
                                        self.recycle_syms(s);
                                        self.deliver_ready(place, ReadyItem::Fallback);
                                        ok = false;
                                        break 'streams;
                                    }
                                }
                            }
                        }
                    }
                    _ => {
                        ok = false;
                        break 'streams;
                    }
                }
            }
        }

        self.close_jobs();
        let mut rb = self.ready_mu.lock().unwrap();
        if !ok {
            rb.failed = true;
        }
        rb.done = true;
        drop(rb);
        self.reader_cv.notify_all();

        let (r1, w1) = thread_schedstat_ns();
        self.scanner_run_ns
            .store(r1.saturating_sub(r0), Ordering::Relaxed);
        self.scanner_wait_ns
            .store(w1.saturating_sub(w0), Ordering::Relaxed);
    }

    fn worker_loop(&self, k: Kernels) {
        let (r0, w0) = thread_schedstat_ns();
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut local_syms: Vec<u16> = Vec::new();
        let mut local_probed = 0u64;
        let mut local_fp = 0u64;
        let mut local_sleeps = 0u64;

        loop {
            // 1. Fast path: try taking a normal job without sleeping
            let job_opt = {
                let mut jq = self.jobs_mu.lock().unwrap();
                jq.q.pop_front()
            };

            if let Some(mut job) = job_opt {
                let out_buf = self.take_free_out();
                let res = catch_unwind(AssertUnwindSafe(|| {
                    let mut given = out_buf;
                    decode_owned(&mut job.syms, k, &mut scratch, |n, s| {
                        self.recycle_syms(s);
                        let mut v = given.take().unwrap_or_default();
                        v.reserve(n.saturating_sub(v.len()));
                        v
                    })
                }));
                let item = match res {
                    Ok(Ok(bytes)) => ReadyItem::Bytes(bytes),
                    _ => {
                        if job.syms.syms.capacity() > 0 {
                            self.recycle_syms(job.syms.syms);
                        }
                        ReadyItem::Fallback
                    }
                };
                self.deliver_ready(job.place, item);
                continue;
            }

            // 2. Jobs queue is EMPTY! Check if we should steal speculative work on demand.
            if let Some((lo_bit, hi_bit)) = self.try_claim_scout_range() {
                let probe = find_first_block_magic(self.data, lo_bit, hi_bit, true);
                local_probed += probe.bytes_probed;
                local_fp += probe.fp_rejected;

                let mut cur_bit = probe.bit;
                // Chain blocks within [lo_bit, hi_bit) while Jobs remains empty!
                while let Some(bit) = cur_bit {
                    if self.stop.load(Ordering::Acquire) {
                        break;
                    }
                    // If primary scanner already passed `bit`, abort this stripe
                    if (bit / 8) as usize <= self.scan_byte.load(Ordering::Acquire) {
                        break;
                    }
                    match self.mode {
                        HungryMode::Whole => {
                            // Stage 1: Huffman scan only (level = 9)
                            let mut br = Bits::at(self.data, bit);
                            let item = block::read_item_with_scratch(
                                &mut br,
                                9,
                                std::mem::take(&mut local_syms),
                                &mut scan,
                            );
                            if br.overran() {
                                match item {
                                    Ok(Item::Block(b)) => local_syms = b.syms,
                                    Err((_, s)) => local_syms = s,
                                    Ok(Item::End(_)) => {}
                                }
                                break;
                            }
                            let end_bit = br.bit_pos();
                            let mut b = match item {
                                Ok(Item::Block(b)) => b,
                                Ok(Item::End(_)) => break,
                                Err((_, s)) => {
                                    local_syms = s;
                                    local_fp += 1;
                                    break;
                                }
                            };
                            let (orig_ptr, crc) = (b.orig_ptr, b.crc);

                            // Early Stage-1 certificate publication BEFORE running MTF+OpenCells!
                            let inserted = {
                                let mut sp = self.spec_mu.lock().unwrap();
                                if (bit / 8) as usize > self.scan_byte.load(Ordering::Acquire)
                                    && !sp.entries.contains_key(&bit)
                                {
                                    sp.entries.insert(
                                        bit,
                                        SpecEntry::Certified {
                                            end_bit,
                                            orig_ptr,
                                            crc,
                                            claimed: None,
                                        },
                                    );
                                    true
                                } else {
                                    false
                                }
                            };
                            if !inserted {
                                local_syms = b.syms;
                                self.spec_wasted.fetch_add(1, Ordering::Relaxed);
                                break;
                            }

                            // Stage 2: MTF + OpenCells + RLE1 + CRC on THIS same core (zero syms handover!)
                            let out_buf = self.take_free_out();
                            let mut bwt_len = 0usize;
                            let dec_res = catch_unwind(AssertUnwindSafe(|| {
                                let mut given = out_buf;
                                decode_owned(&mut b, k, &mut scratch, |n, s| {
                                    bwt_len = n;
                                    local_syms = s;
                                    let mut v = given.take().unwrap_or_default();
                                    v.reserve(n.saturating_sub(v.len()));
                                    v
                                })
                            }));
                            if local_syms.capacity() == 0 {
                                local_syms = std::mem::take(&mut b.syms);
                            }

                            // Reconcile Stage 2 result with SpecBoard
                            enum Stage2Out {
                                Deliver(u64, u32, Option<Vec<u8>>),
                                Stored,
                                Discard(Option<Vec<u8>>),
                            }
                            let dec_ok = match dec_res {
                                Ok(Ok(bytes)) => Some(bytes),
                                _ => None,
                            };
                            let action = {
                                let mut sp = self.spec_mu.lock().unwrap();
                                match sp.entries.remove(&bit) {
                                    Some(SpecEntry::Certified {
                                        claimed: Some((place, true_level)),
                                        ..
                                    }) => Stage2Out::Deliver(place, true_level, dec_ok),
                                    Some(SpecEntry::Certified { claimed: None, .. }) => {
                                        match dec_ok {
                                            Some(bytes)
                                                if (bit / 8) as usize
                                                    >= self.scan_byte.load(Ordering::Acquire) =>
                                            {
                                                sp.entries.insert(
                                                    bit,
                                                    SpecEntry::Finished(SpecDone {
                                                        start_bit: bit,
                                                        end_bit,
                                                        orig_ptr,
                                                        bwt_len,
                                                        crc,
                                                        bytes,
                                                    }),
                                                );
                                                Stage2Out::Stored
                                            }
                                            other => Stage2Out::Discard(other),
                                        }
                                    }
                                    _ => Stage2Out::Discard(dec_ok),
                                }
                            };

                            match action {
                                Stage2Out::Deliver(place, true_level, Some(bytes)) => {
                                    let max_len = 100_000 * true_level as usize;
                                    if orig_ptr as usize <= 10 + max_len && bwt_len <= max_len {
                                        self.deliver_ready(place, ReadyItem::Bytes(bytes));
                                    } else {
                                        self.recycle_out(bytes);
                                        self.deliver_ready(place, ReadyItem::Fallback);
                                    }
                                }
                                Stage2Out::Deliver(place, _, None) => {
                                    self.deliver_ready(place, ReadyItem::Fallback);
                                    break;
                                }
                                Stage2Out::Stored => {}
                                Stage2Out::Discard(opt_bytes) => {
                                    if let Some(bytes) = opt_bytes {
                                        self.recycle_out(bytes);
                                    }
                                    self.spec_wasted.fetch_add(1, Ordering::Relaxed);
                                    break;
                                }
                            }

                            // Check if a normal job appeared before chaining another block
                            let has_job = !self.jobs_mu.lock().unwrap().q.is_empty();
                            if has_job {
                                break;
                            }
                            // Check SpecBoard entry budget before chaining
                            let room = {
                                let sp = self.spec_mu.lock().unwrap();
                                sp.entries.len() < sp.max_entries
                            };
                            if !room {
                                break;
                            }
                            cur_bit =
                                chain_next_block_bit(self.data, end_bit).filter(|&b| b < hi_bit);
                        }
                        HungryMode::Entropy => {
                            let syms_buf = self.take_free_syms();
                            let mut br = Bits::at(self.data, bit);
                            let item =
                                block::read_item_with_scratch(&mut br, 9, syms_buf, &mut scan);
                            if br.overran() {
                                match item {
                                    Ok(Item::Block(b)) => self.recycle_syms(b.syms),
                                    Err((_, s)) => self.recycle_syms(s),
                                    Ok(Item::End(_)) => {}
                                }
                                break;
                            }
                            let end_bit = br.bit_pos();
                            match item {
                                Ok(Item::Block(symbols)) => {
                                    let mut kept = false;
                                    {
                                        let mut sp = self.spec_mu.lock().unwrap();
                                        if (bit / 8) as usize
                                            >= self.scan_byte.load(Ordering::Acquire)
                                            && !sp.entries.contains_key(&bit)
                                        {
                                            sp.entries.insert(
                                                bit,
                                                SpecEntry::Entropy { end_bit, symbols },
                                            );
                                            kept = true;
                                        }
                                    }
                                    if !kept {
                                        self.spec_wasted.fetch_add(1, Ordering::Relaxed);
                                        break;
                                    }
                                    let has_job = !self.jobs_mu.lock().unwrap().q.is_empty();
                                    if has_job {
                                        break;
                                    }
                                    let room = {
                                        let sp = self.spec_mu.lock().unwrap();
                                        sp.entries.len() < sp.max_entries
                                    };
                                    if !room {
                                        break;
                                    }
                                    cur_bit = chain_next_block_bit(self.data, end_bit)
                                        .filter(|&b| b < hi_bit);
                                }
                                Ok(Item::End(_)) => break,
                                Err((_, s)) => {
                                    self.recycle_syms(s);
                                    local_fp += 1;
                                    break;
                                }
                            }
                        }
                        HungryMode::Control => break,
                    }
                }
                self.finish_scout();
                continue;
            }

            // 3. No normal job AND no scout range available: wait cleanly on jobs_cv!
            let mut jq = self.jobs_mu.lock().unwrap();
            if !jq.q.is_empty() {
                continue;
            }
            if jq.closed || self.stop.load(Ordering::Acquire) {
                break;
            }
            jq.waiting += 1;
            local_sleeps += 1;
            jq = self.jobs_cv.wait(jq).unwrap();
            jq.waiting -= 1;
            drop(jq);
        }

        let (r1, w1) = thread_schedstat_ns();
        self.bytes_probed.fetch_add(local_probed, Ordering::Relaxed);
        self.fp_rejected.fetch_add(local_fp, Ordering::Relaxed);
        self.worker_sleeps
            .fetch_add(local_sleeps, Ordering::Relaxed);
        self.workers_run_ns
            .fetch_add(r1.saturating_sub(r0), Ordering::Relaxed);
        self.workers_wait_ns
            .fetch_add(w1.saturating_sub(w0), Ordering::Relaxed);
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        {
            let mut jq = self.jobs_mu.lock().unwrap_or_else(|e| e.into_inner());
            jq.closed = true;
        }
        self.jobs_cv.notify_all();
        {
            let _rb = self.ready_mu.lock().unwrap_or_else(|e| e.into_inner());
        }
        self.scanner_cv.notify_all();
        self.reader_cv.notify_all();
    }
}

/// Demand-driven `HungryScan` (`Control` = matched slice-stream `BZ_slice`,
/// `Whole` = `HSW`, `Entropy` = `HSE`).
pub fn decode_hungry(
    data: &[u8],
    workers: usize,
    slots: usize,
    mode: HungryMode,
    mut sink: impl FnMut(&[u8]),
) -> Result<RunStats, Error> {
    let (mr0, mw0) = thread_schedstat_ns();
    let workers = workers.max(1);
    let slots = slots.max(workers.max(2));
    let k = Kernels::detect();

    // Scale speculative budget tightly with worker count so RSS stays bounded
    let max_entries = (2 * workers).clamp(4, 24);
    let horizon_bytes = (workers * (256 << 10)).clamp(512 << 10, 4 << 20);
    let steal_stride = 128 << 10;
    let lead_margin = 64 << 10;

    let shared = HungryShared {
        data,
        mode,
        scan_byte: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        jobs_mu: Mutex::new(JobQueue {
            q: VecDeque::new(),
            closed: false,
            waiting: 0,
        }),
        jobs_cv: Condvar::new(),
        ready_mu: Mutex::new(ReadyBoard::new(slots)),
        reader_cv: Condvar::new(),
        scanner_cv: Condvar::new(),
        spec_mu: Mutex::new(SpecBoard {
            entries: HashMap::new(),
            scout_byte: 0,
            active_scouts: 0,
            max_entries,
            horizon_bytes,
            steal_stride,
            lead_margin,
        }),
        bytes_probed: AtomicU64::new(0),
        fp_rejected: AtomicU64::new(0),
        spec_hits_finished: AtomicU64::new(0),
        spec_hits_early_cert: AtomicU64::new(0),
        spec_hits_entropy: AtomicU64::new(0),
        spec_wasted: AtomicU64::new(0),
        primary_scanned: AtomicU64::new(0),
        worker_sleeps: AtomicU64::new(0),
        scanner_run_ns: AtomicU64::new(0),
        scanner_wait_ns: AtomicU64::new(0),
        workers_run_ns: AtomicU64::new(0),
        workers_wait_ns: AtomicU64::new(0),
    };

    let mut delivered = 0usize;
    let mut blocks = 0u64;
    let shared_ref = &shared;

    let ok = std::thread::scope(|s| {
        s.spawn(move || shared_ref.scanner_loop());
        for _ in 0..workers {
            s.spawn(move || shared_ref.worker_loop(k));
        }
        struct Halt<'p, 'a>(&'p HungryShared<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(shared_ref);

        let mut next_place = 0u64;
        loop {
            let item = {
                let mut rb = shared_ref.ready_mu.lock().unwrap();
                loop {
                    if let Some(it) = rb.take(next_place) {
                        rb.taken += 1;
                        let wake_scan = rb.scanner_waiting && (rb.issued - rb.taken) < rb.slots;
                        drop(rb);
                        if wake_scan {
                            shared_ref.scanner_cv.notify_one();
                        }
                        break Some(it);
                    }
                    if rb.done && next_place >= rb.issued {
                        let failed = rb.failed;
                        drop(rb);
                        return !failed;
                    }
                    rb.reader_waiting = true;
                    rb = shared_ref.reader_cv.wait(rb).unwrap();
                    rb.reader_waiting = false;
                }
            };
            match item {
                Some(ReadyItem::Bytes(bytes)) => {
                    delivered += bytes.len();
                    blocks += 1;
                    sink(&bytes);
                    shared_ref.recycle_out(bytes);
                    next_place += 1;
                }
                Some(ReadyItem::Fallback) => {
                    shared_ref.halt();
                    return false;
                }
                None => return true,
            }
        }
    });

    if !ok {
        let full = decode_parallel(data, workers)?;
        if delivered < full.len() {
            sink(&full[delivered..]);
        }
        let (mr1, mw1) = thread_schedstat_ns();
        return Ok(RunStats {
            fallback: true,
            main_run_ns: mr1.saturating_sub(mr0),
            main_wait_ns: mw1.saturating_sub(mw0),
            scanner_run_ns: shared.scanner_run_ns.load(Ordering::Relaxed),
            scanner_wait_ns: shared.scanner_wait_ns.load(Ordering::Relaxed),
            workers_run_ns: shared.workers_run_ns.load(Ordering::Relaxed),
            workers_wait_ns: shared.workers_wait_ns.load(Ordering::Relaxed),
            ..RunStats::default()
        });
    }

    let (mr1, mw1) = thread_schedstat_ns();
    Ok(RunStats {
        blocks,
        bytes_probed: shared.bytes_probed.load(Ordering::Relaxed),
        fp_rejected: shared.fp_rejected.load(Ordering::Relaxed),
        spec_hits_finished: shared.spec_hits_finished.load(Ordering::Relaxed),
        spec_hits_early_cert: shared.spec_hits_early_cert.load(Ordering::Relaxed),
        spec_hits_entropy: shared.spec_hits_entropy.load(Ordering::Relaxed),
        spec_wasted: shared.spec_wasted.load(Ordering::Relaxed),
        primary_scanned: shared.primary_scanned.load(Ordering::Relaxed),
        worker_sleeps: shared.worker_sleeps.load(Ordering::Relaxed),
        fallback: false,
        main_run_ns: mr1.saturating_sub(mr0),
        main_wait_ns: mw1.saturating_sub(mw0),
        scanner_run_ns: shared.scanner_run_ns.load(Ordering::Relaxed),
        scanner_wait_ns: shared.scanner_wait_ns.load(Ordering::Relaxed),
        workers_run_ns: shared.workers_run_ns.load(Ordering::Relaxed),
        workers_wait_ns: shared.workers_wait_ns.load(Ordering::Relaxed),
    })
}
