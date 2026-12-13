#![forbid(unsafe_code)]
//! Streaming parallel block-boundary discovery, cheap header pre-filtering, and exact
//! bit-chain reconciliation with zero-loss serial fallback over arbitrary `std::io::Read`.

use crate::bits::Bits;
use crate::block::{self, Item, BLOCK_MAGIC, END_MAGIC};
use crate::stream::{Event, Scanner, Source};
use crate::{decode_block, Error, ErrorKind, Kernels, Scratch};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Default sliding-window compressed chunk size (2 MiB).
pub const DEFAULT_CHUNK_BYTES: usize = 2 << 20;
/// Maximum item size before falling back to serial `Scanner` (matches `stream.rs::MAX_ITEM`).
pub const MAX_ITEM_BYTES: usize = 64 << 20;

#[derive(Clone, Copy)]
struct Pattern {
    u_ne: u16,
    d: u8,
    end: bool,
}

/// 32 `BLOCK_MAGIC`-only patterns (d = 1..=32), halving bitset density vs `pooled.rs`'s 64.
const fn block_only_patterns() -> [Pattern; 32] {
    let mut p = [Pattern {
        u_ne: 0,
        d: 0,
        end: false,
    }; 32];
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[(d - 1) as usize] = Pattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
            end: false,
        };
        d += 1;
    }
    p
}

/// 64 (`BLOCK_MAGIC` + `END_MAGIC`) patterns matching `pooled.rs` for Grid 1 comparison.
const fn both_patterns() -> [Pattern; 64] {
    let mut p = [Pattern {
        u_ne: 0,
        d: 0,
        end: false,
    }; 64];
    let mut i = 0;
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = Pattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
            end: false,
        };
        let e = ((END_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i + 1] = Pattern {
            u_ne: u16::from_ne_bytes(e.to_be_bytes()),
            d,
            end: true,
        };
        i += 2;
        d += 1;
    }
    p
}

const BLOCK_PATTERNS: [Pattern; 32] = block_only_patterns();
const BOTH_PATTERNS: [Pattern; 64] = both_patterns();

const fn make_block_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = BLOCK_PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

const fn make_both_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        let u = BOTH_PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static BLOCK_BITSET: [u64; 1024] = make_block_bitset();
static BOTH_BITSET: [u64; 1024] = make_both_bitset();

#[inline(always)]
fn hit_block(u: u16) -> u64 {
    let u = u as usize;
    (BLOCK_BITSET[u >> 6] >> (u & 63)) & 1
}

#[inline(always)]
fn hit_both(u: u16) -> u64 {
    let u = u as usize;
    (BOTH_BITSET[u >> 6] >> (u & 63)) & 1
}

/// Read 48 MSB-first bits from `data` starting at local bit offset `bit`.
#[inline]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit % 8)) >> 16)
}

/// Speculated stream level from `BZh[1-9]` immediately preceding byte-aligned local `bit`.
#[inline]
pub fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    let p = (bit / 8) as usize;
    match data.get(p - 4..p)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

#[inline]
fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

#[cold]
#[inline(never)]
fn confirm_block_at(data: &[u8], q: usize, out: &mut Vec<u64>, cold_hits: &mut u64) {
    *cold_hits += 1;
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // Largest `d` first so confirmed bit offsets emerge strictly ascending.
    for p in BLOCK_PATTERNS.iter().rev() {
        if p.u_ne == u {
            let bit = (q as u64) * 8 - p.d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

#[cold]
#[inline(never)]
fn confirm_block_chunk32(data: &[u8], q: usize, out: &mut Vec<u64>, cold_hits: &mut u64) {
    for i in 0..8 {
        let at = q + 4 * i;
        if hit_block(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
            confirm_block_at(data, at, out, cold_hits);
        }
    }
}

/// `F4_block_only`: zero-spill 32-byte chunked stride-4 finder with 32-pattern `BLOCK_MAGIC`-only
/// 8 KiB bitset (`[u64; 1024]`). Emits every local bit offset of `BLOCK_MAGIC` in `data`,
/// strictly ascending, with zero missed hits and zero duplicates.
pub fn find_blocks_block_only(data: &[u8], out: &mut Vec<u64>, cold_hits: &mut u64) {
    let to = last_probe(data.len());
    let mut q = 4usize;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    let (chunks, _) = data[q..limit].as_chunks::<32>();
    for chunk in chunks {
        let w0 = u64::from_ne_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let w1 = u64::from_ne_bytes([
            chunk[8], chunk[9], chunk[10], chunk[11], chunk[12], chunk[13], chunk[14], chunk[15],
        ]);
        let w2 = u64::from_ne_bytes([
            chunk[16], chunk[17], chunk[18], chunk[19], chunk[20], chunk[21], chunk[22], chunk[23],
        ]);
        let w3 = u64::from_ne_bytes([
            chunk[24], chunk[25], chunk[26], chunk[27], chunk[28], chunk[29], chunk[30], chunk[31],
        ]);
        let any = hit_block(w0 as u16)
            | hit_block((w0 >> 32) as u16)
            | hit_block(w1 as u16)
            | hit_block((w1 >> 32) as u16)
            | hit_block(w2 as u16)
            | hit_block((w2 >> 32) as u16)
            | hit_block(w3 as u16)
            | hit_block((w3 >> 32) as u16);
        if any != 0 {
            confirm_block_chunk32(data, q, out, cold_hits);
        }
        q += 32;
    }
    while q <= to {
        if hit_block(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_block_at(data, q, out, cold_hits);
        }
        q += 4;
    }
}

#[cold]
#[inline(never)]
fn confirm_both_at(data: &[u8], q: usize, out: &mut Vec<u64>, cold_hits: &mut u64) {
    *cold_hits += 1;
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    for d in (1..=32u8).rev() {
        for p in BOTH_PATTERNS
            .iter()
            .filter(|p| p.d == d && p.u_ne == u && !p.end)
        {
            let bit = (q as u64) * 8 - p.d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// Matched 64-pattern (`BLOCK_MAGIC` + `END_MAGIC`) finder replicating `pooled.rs::find_blocks`
/// for Grid 1 controlled comparison.
pub fn find_blocks_pooled64(data: &[u8], out: &mut Vec<u64>, cold_hits: &mut u64) {
    let to = last_probe(data.len());
    let mut q = 4usize;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit_both(w0 as u16)
            | hit_both((w0 >> 32) as u16)
            | hit_both(w1 as u16)
            | hit_both((w1 >> 32) as u16)
            | hit_both(w2 as u16)
            | hit_both((w2 >> 32) as u16)
            | hit_both(w3 as u16)
            | hit_both((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit_both(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm_both_at(data, at, out, cold_hits);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit_both(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_both_at(data, q, out, cold_hits);
        }
        q += 4;
    }
}

/// Result of cheap `< 30 ns` header pre-filter on a speculative candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefilter {
    /// Header passed all fast sanity checks; proceed to full Huffman decode.
    Pass,
    /// Candidate is mathematically invalid as a block at `level` (false-positive magic).
    Reject,
    /// Candidate header extends past current window buffer (defer/fallback if on true chain).
    Overran,
}

/// Fast zero-allocation pre-validation of a speculative `BLOCK_MAGIC` candidate before
/// touching `ScanScratch`, building Huffman tables, or reserving `Vec<u16>`.
/// Guarantees 0% false negatives on every valid bzip2 block of `level` (1..=9).
#[inline]
pub fn prefilter_block_header(data: &[u8], local_bit: u64, level: u32) -> Prefilter {
    let mut br = Bits::at(data, local_bit);
    let magic = ((br.bits(24) as u64) << 24) | (br.bits(24) as u64);
    if br.overran() {
        return Prefilter::Overran;
    }
    if magic != BLOCK_MAGIC {
        return Prefilter::Reject;
    }
    let _crc = br.bits(32);
    let randomised = br.bit();
    let orig_ptr = br.bits(24);
    if br.overran() {
        return Prefilter::Overran;
    }
    if randomised || (orig_ptr as usize) > 10 + 100_000 * level as usize {
        return Prefilter::Reject;
    }
    let in_use16 = br.bits(16) as u16;
    if br.overran() {
        return Prefilter::Overran;
    }
    if in_use16 == 0 {
        return Prefilter::Reject;
    }
    let groups16 = in_use16.count_ones();
    let mut any_sym = false;
    for _ in 0..groups16 {
        let w = br.bits(16);
        if w != 0 {
            any_sym = true;
        }
    }
    if br.overran() {
        return Prefilter::Overran;
    }
    if !any_sym {
        return Prefilter::Reject;
    }
    let n_groups = br.bits(3) as usize;
    let n_sel = br.bits(15) as usize;
    if br.overran() {
        return Prefilter::Overran;
    }
    if !(2..=6).contains(&n_groups) || n_sel < 1 {
        return Prefilter::Reject;
    }
    Prefilter::Pass
}

/// One discovered speculative block candidate inside a sliding `ChunkWindow`.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    /// Monotonic global candidate index across the entire stream.
    pub id: u64,
    /// Absolute stream bit offset of this candidate's 48-bit `BLOCK_MAGIC`.
    pub abs_bit: u64,
    /// Speculated bzip2 level (1..=9).
    pub level: u32,
}

/// A refcounted compressed window produced incrementally from `impl Read`.
pub struct ChunkWindow {
    /// Absolute byte offset in the compressed stream of `data[0]`.
    pub base_byte: u64,
    /// Compressed bytes `[base_byte .. base_byte + data.len())`.
    pub data: Arc<Vec<u8>>,
    /// Candidates dispatched for this window (strictly ascending `abs_bit`).
    pub cands: Vec<Candidate>,
    /// True iff `data` reaches EOF of the underlying `impl Read`.
    pub eof: bool,
    /// First deferred `BLOCK_MAGIC` absolute bit offset (starts the next window), if any.
    pub next_deferred_bit: Option<u64>,
    /// If true, this chunk could not safely defer/discover (e.g., `MAX_ITEM` reached with `< 2`
    /// candidates) and the reconciler should switch to exact serial fallback.
    pub force_fallback: bool,
}

/// Statistics collected by the streaming chunk feeder/finder.
#[derive(Clone, Copy, Debug, Default)]
pub struct FinderStats {
    pub finder_ns: u64,
    pub read_ns: u64,
    pub chunks_emitted: u64,
    pub cands_dispatched: u64,
    pub cold_hits: u64,
    pub tail_carry_bytes: u64,
}

/// Messages sent from the streaming feeder to the reconciler/dispatch channel.
pub enum FeederMsg {
    Window(Arc<ChunkWindow>),
    /// Raw non-overlapping chunk sent after `fallback_mode` was signalled by the reconciler.
    RawFallback(Vec<u8>),
    ReadErr(std::io::Error),
    Done,
}

/// Spawns the streaming `impl Read` chunk feeder + incremental `F4_block_only` discovery thread.
///
/// The feeder maintains at most `queue_cap` windows in flight and recycles chunk buffers via
/// `free_chunks` so memory stays strictly bounded regardless of total input size.
#[allow(clippy::too_many_arguments)]
pub fn spawn_feeder<R, FW, FD>(
    mut reader: R,
    chunk_bytes: usize,
    queue_cap: usize,
    fallback_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    free_chunks: Arc<Mutex<Vec<Vec<u8>>>>,
    finder_stats: Arc<Mutex<FinderStats>>,
    telemetry: Arc<crate::thread_stats::RunTelemetry>,
    on_window: FW,
    on_done: FD,
) -> (Receiver<FeederMsg>, std::thread::JoinHandle<()>)
where
    R: Read + Send + 'static,
    FW: Fn(&Arc<ChunkWindow>) + Send + 'static,
    FD: Fn() + Send + 'static,
{
    let chunk_bytes = chunk_bytes.max(64 << 10);
    let (tx, rx): (SyncSender<FeederMsg>, Receiver<FeederMsg>) = sync_channel(queue_cap.max(2));
    let handle = std::thread::Builder::new()
        .name("mibz2-find".into())
        .spawn(move || {
            let s0 = crate::thread_stats::SchedSnap::now();
            run_feeder(
                &mut reader,
                chunk_bytes,
                &tx,
                &fallback_flag,
                &cancel_flag,
                &free_chunks,
                &finder_stats,
                &on_window,
                &on_done,
            );
            let sd = crate::thread_stats::SchedSnap::now().delta(s0);
            telemetry.add_feeder(sd);
            if let Ok(st) = finder_stats.lock() {
                telemetry.finder_ns.fetch_add(st.finder_ns, Ordering::Relaxed);
                telemetry.read_ns.fetch_add(st.read_ns, Ordering::Relaxed);
                telemetry
                    .chunks_emitted
                    .fetch_add(st.chunks_emitted, Ordering::Relaxed);
                telemetry
                    .cands_dispatched
                    .fetch_add(st.cands_dispatched, Ordering::Relaxed);
                telemetry.cold_hits.fetch_add(st.cold_hits, Ordering::Relaxed);
                telemetry
                    .tail_carry_bytes
                    .fetch_add(st.tail_carry_bytes, Ordering::Relaxed);
            }
        })
        .expect("spawn mibz2-find");
    (rx, handle)
}

fn take_chunk_buf(free_chunks: &Mutex<Vec<Vec<u8>>>, cap: usize) -> Vec<u8> {
    if let Ok(mut g) = free_chunks.lock() {
        if let Some(mut v) = g.pop() {
            v.clear();
            if v.capacity() < cap {
                v.reserve(cap - v.capacity());
            }
            return v;
        }
    }
    Vec::with_capacity(cap)
}

pub fn recycle_chunk_buf(free_chunks: &Mutex<Vec<Vec<u8>>>, data: Arc<Vec<u8>>) {
    if let Ok(mut v) = Arc::try_unwrap(data) {
        if v.capacity() <= (8 << 20) {
            if let Ok(mut g) = free_chunks.lock() {
                if g.len() < 4 {
                    v.clear();
                    g.push(v);
                }
            }
        }
    }
}

fn read_until_target<R: Read>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    target: usize,
    read_ns: &mut u64,
) -> Result<bool, std::io::Error> {
    let mut eof = false;
    while buf.len() < target {
        let old_len = buf.len();
        let want = (target - old_len).min(1 << 20);
        buf.resize(old_len + want, 0);
        let t0 = Instant::now();
        let res = reader.read(&mut buf[old_len..old_len + want]);
        *read_ns += t0.elapsed().as_nanos() as u64;
        match res {
            Ok(0) => {
                buf.truncate(old_len);
                eof = true;
                break;
            }
            Ok(n) => {
                buf.truncate(old_len + n);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
                buf.truncate(old_len);
                continue;
            }
            Err(e) => {
                buf.truncate(old_len);
                return Err(e);
            }
        }
    }
    Ok(eof)
}

#[allow(clippy::too_many_arguments)]
fn run_feeder<R: Read, FW: Fn(&Arc<ChunkWindow>), FD: Fn()>(
    reader: &mut R,
    chunk_bytes: usize,
    tx: &SyncSender<FeederMsg>,
    fallback_flag: &AtomicBool,
    cancel_flag: &AtomicBool,
    free_chunks: &Mutex<Vec<Vec<u8>>>,
    finder_stats: &Mutex<FinderStats>,
    on_window: &FW,
    on_done: &FD,
) {
    let mut stats = FinderStats::default();
    let mut buf = take_chunk_buf(free_chunks, chunk_bytes + (64 << 10));
    let mut base_byte: u64 = 0;
    let mut min_accept_abs_bit: u64 = 0;
    let mut next_cand_id: u64 = 0;
    let mut last_level: u32 = 9;
    let mut local_hits: Vec<u64> = Vec::with_capacity(256);

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            break;
        }
        if fallback_flag.load(Ordering::Acquire) {
            // Drain remaining raw bytes directly to the serial fallback without overlapping.
            // `buf` may contain an un-emitted carried tail; skip it because the reconciler
            // already received those bytes in the prior window.
            buf.clear();
            let mut raw = vec![0u8; 1 << 20];
            loop {
                if cancel_flag.load(Ordering::Acquire) {
                    break;
                }
                let t0 = Instant::now();
                let res = reader.read(&mut raw);
                stats.read_ns += t0.elapsed().as_nanos() as u64;
                match res {
                    Ok(0) => {
                        let _ = tx.send(FeederMsg::Done);
                        break;
                    }
                    Ok(n) => {
                        if tx.send(FeederMsg::RawFallback(raw[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => {
                        let _ = tx.send(FeederMsg::ReadErr(e));
                        break;
                    }
                }
            }
            break;
        }

        let mut target = (buf.len() + chunk_bytes).max(chunk_bytes);
        let mut eof;
        let mut force_fallback = false;
        let mut cands: Vec<Candidate> = Vec::new();
        let mut deferred_bit: Option<u64> = None;

        loop {
            match read_until_target(reader, &mut buf, target, &mut stats.read_ns) {
                Ok(reached_eof) => eof = reached_eof,
                Err(e) => {
                    let _ = tx.send(FeederMsg::ReadErr(e));
                    on_done();
                    if let Ok(mut g) = finder_stats.lock() {
                        *g = stats;
                    }
                    return;
                }
            }

            // Detect stream header at very start of stream if present.
            if base_byte == 0 && buf.len() >= 4 {
                if let [b'B', b'Z', b'h', l @ b'1'..=b'9'] = buf[0..4] {
                    last_level = (l - b'0') as u32;
                }
            }

            local_hits.clear();
            let t0 = Instant::now();
            find_blocks_block_only(&buf, &mut local_hits, &mut stats.cold_hits);
            stats.finder_ns += t0.elapsed().as_nanos() as u64;

            // Filter hits to those >= min_accept_abs_bit.
            let accepted_count = local_hits
                .iter()
                .filter(|&&lb| base_byte * 8 + lb >= min_accept_abs_bit)
                .count();

            if eof || accepted_count >= 2 || buf.len() >= MAX_ITEM_BYTES {
                let mut accepted: Vec<u64> = local_hits
                    .iter()
                    .copied()
                    .filter(|&lb| base_byte * 8 + lb >= min_accept_abs_bit)
                    .collect();

                if !eof && accepted.len() < 2 {
                    force_fallback = true;
                }

                let dispatch_len = if !eof && !force_fallback && accepted.len() >= 2 {
                    let last_lb = accepted.pop().unwrap();
                    deferred_bit = Some(base_byte * 8 + last_lb);
                    accepted.len()
                } else {
                    accepted.len()
                };

                cands.reserve(dispatch_len);
                for &lb in &accepted[..dispatch_len] {
                    if let Some(l) = header_level(&buf, lb) {
                        last_level = l;
                    }
                    cands.push(Candidate {
                        id: next_cand_id,
                        abs_bit: base_byte * 8 + lb,
                        level: last_level,
                    });
                    next_cand_id += 1;
                }
                break;
            }
            target = (buf.len() * 2).min(MAX_ITEM_BYTES);
        }

        // Prepare next buffer carrying the deferred suffix (minus 4 bytes to preserve any BZh header).
        let mut next_buf = Vec::new();
        let next_base = if let Some(def_abs_bit) = deferred_bit {
            let def_local_byte = ((def_abs_bit / 8) - base_byte) as usize;
            let carry_from = def_local_byte.saturating_sub(4);
            let carry_len = buf.len() - carry_from;
            stats.tail_carry_bytes += carry_len as u64;
            next_buf = take_chunk_buf(free_chunks, chunk_bytes + carry_len + (64 << 10));
            next_buf.extend_from_slice(&buf[carry_from..]);
            min_accept_abs_bit = def_abs_bit;
            base_byte + carry_from as u64
        } else {
            let nb = base_byte + buf.len() as u64;
            min_accept_abs_bit = nb * 8;
            nb
        };

        stats.chunks_emitted += 1;
        stats.cands_dispatched += cands.len() as u64;

        let win = Arc::new(ChunkWindow {
            base_byte,
            data: Arc::new(buf),
            cands,
            eof,
            next_deferred_bit: deferred_bit,
            force_fallback,
        });

        if tx.send(FeederMsg::Window(Arc::clone(&win))).is_err() {
            break;
        }
        if !win.force_fallback {
            on_window(&win);
        }
        if eof {
            let _ = tx.send(FeederMsg::Done);
            break;
        }
        if force_fallback {
            // Wait for reconciler to switch to fallback or cancel; continue feeding raw bytes.
            fallback_flag.store(true, Ordering::Release);
            on_done();
            buf = Vec::new();
            continue;
        }
        buf = next_buf;
        base_byte = next_base;
    }

    on_done();
    if let Ok(mut g) = finder_stats.lock() {
        *g = stats;
    }
}

/// Exact `stream::Source` for seamless serial fallback from any absolute stream byte offset,
/// consuming already-queued `ChunkWindow`s (deduplicating overlapping tails) and then raw chunks
/// from the feeder thread with zero lost or duplicated bytes.
pub struct FallbackSource {
    rx: Receiver<FeederMsg>,
    buf: Vec<u8>,
    /// Absolute stream byte offset of `buf[0]`.
    base: u64,
    /// Absolute stream byte offset of the next byte not yet appended to `buf`.
    fed_end: u64,
    released: u64,
    eof: bool,
    read_err: Option<std::io::Error>,
}

impl FallbackSource {
    /// Seed the fallback source with bytes starting at `start_byte` from the active window,
    /// plus any already-received future windows and the live feeder `Receiver`.
    pub fn new(
        start_byte: u64,
        seed_windows: Vec<Arc<ChunkWindow>>,
        rx: Receiver<FeederMsg>,
    ) -> Self {
        let mut src = Self {
            rx,
            buf: Vec::new(),
            base: start_byte,
            fed_end: start_byte,
            released: start_byte,
            eof: false,
            read_err: None,
        };
        for w in seed_windows {
            src.append_window(&w);
        }
        src
    }

    pub fn take_read_error(&mut self) -> Option<std::io::Error> {
        self.read_err.take()
    }

    fn append_window(&mut self, w: &ChunkWindow) {
        let w_end = w.base_byte + w.data.len() as u64;
        if w_end > self.fed_end {
            let skip = self.fed_end.saturating_sub(w.base_byte) as usize;
            self.buf.extend_from_slice(&w.data[skip..]);
            self.fed_end = w_end;
        }
        if w.eof {
            self.eof = true;
        }
    }

    fn compact(&mut self) {
        let drop_n = self.released.saturating_sub(self.base) as usize;
        if drop_n >= (4 << 20) && drop_n <= self.buf.len() {
            self.buf.drain(..drop_n);
            self.base += drop_n as u64;
        }
    }
}

impl Source for FallbackSource {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        self.compact();
        let need_end = from.saturating_add(want as u64);
        while !self.eof && self.fed_end < need_end {
            match self.rx.recv() {
                Ok(FeederMsg::Window(w)) => self.append_window(&w),
                Ok(FeederMsg::RawFallback(bytes)) => {
                    self.buf.extend_from_slice(&bytes);
                    self.fed_end += bytes.len() as u64;
                }
                Ok(FeederMsg::ReadErr(e)) => {
                    self.read_err = Some(e);
                    self.eof = true;
                    return Err(ErrorKind::Cancelled);
                }
                Ok(FeederMsg::Done) | Err(_) => {
                    self.eof = true;
                    break;
                }
            }
        }
        let off = from.saturating_sub(self.base) as usize;
        let slice = self.buf.get(off..).unwrap_or(&[]);
        Ok((slice, self.eof))
    }

    fn release(&mut self, upto: u64) {
        self.released = self.released.max(upto);
    }
}

/// Stream state tracked by the exact bit-chain reconciler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainState {
    Header { first: bool },
    Stream { level: u32, combined: u32 },
    Done,
}

/// Complete exact serial fallback from `(state, bit, block_index)` to EOF or exact `Error`,
/// delivering every remaining decoded block slice in order to `sink`.
pub fn finish_serial_fallback<I: crate::bwt::InverseBwt>(
    mut state: ChainState,
    mut bit: u64,
    mut block_index: u64,
    mut src: FallbackSource,
    kernels: Kernels,
    sink: &mut impl FnMut(&[u8]),
    fallback_blocks: &mut u64,
) -> Result<(), (Option<std::io::Error>, Error)> {
    // If we are at the very start of the stream (`bit == 0` and `Header { first: true }`),
    // delegate directly to `Scanner::new(src)` for 100% identical state machine behavior.
    let mut scratch = Scratch::<I>::default();
    let mut scan_scratch = block::ScanScratch::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut lookahead: usize = 2 << 20;

    if bit == 0 && matches!(state, ChainState::Header { first: true }) {
        let mut sc = Scanner::new(src);
        loop {
            match sc.next(std::mem::take(&mut syms)) {
                Ok(Event::Done) => return Ok(()),
                Ok(Event::Block {
                    index,
                    bit: b_bit,
                    symbols,
                    ..
                }) => {
                    *fallback_blocks += 1;
                    out.clear();
                    decode_block(&symbols, kernels, &mut scratch, &mut out).map_err(|kind| {
                        (
                            None,
                            Error {
                                kind,
                                block: Some(index),
                                bit: Some(b_bit),
                            },
                        )
                    })?;
                    sink(&out);
                    syms = symbols.syms;
                }
                Err(e) => return Err((None, e)),
            }
        }
    }

    loop {
        match state {
            ChainState::Done => return Ok(()),
            ChainState::Header { first } => {
                let at = bit;
                let (data, eof) = match src.view(at / 8, 4) {
                    Ok(v) => v,
                    Err(kind) => {
                        return Err((
                            src.take_read_error(),
                            Error {
                                kind,
                                block: None,
                                bit: Some(at),
                            },
                        ));
                    }
                };
                if data.is_empty() && eof {
                    if first {
                        return Err((
                            None,
                            Error {
                                kind: ErrorKind::Empty,
                                block: None,
                                bit: Some(at),
                            },
                        ));
                    }
                    state = ChainState::Done;
                    continue;
                }
                match data {
                    [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                        state = ChainState::Stream {
                            level: (l - b'0') as u32,
                            combined: 0,
                        };
                        bit += 32;
                    }
                    _ => {
                        return Err((
                            None,
                            Error {
                                kind: if first {
                                    ErrorKind::NotBz2
                                } else {
                                    ErrorKind::TrailingData
                                },
                                block: None,
                                bit: Some(at),
                            },
                        ));
                    }
                }
            }
            ChainState::Stream { level, combined } => {
                let at = bit;
                let base = at / 8;
                let (data, eof) = match src.view(base, lookahead) {
                    Ok(v) => v,
                    Err(kind) => {
                        return Err((
                            src.take_read_error(),
                            Error {
                                kind,
                                block: Some(block_index),
                                bit: Some(at),
                            },
                        ));
                    }
                };
                let mut br = Bits::at(data, at % 8);
                let given = std::mem::take(&mut syms);
                let item = block::read_item_with_scratch(&mut br, level, given, &mut scan_scratch);
                let used = br.bit_pos() - (at % 8);
                if br.overran() {
                    if eof {
                        return Err((
                            None,
                            Error {
                                kind: ErrorKind::Truncated,
                                block: Some(block_index),
                                bit: Some(at),
                            },
                        ));
                    }
                    if lookahead >= MAX_ITEM_BYTES {
                        return Err((
                            None,
                            Error {
                                kind: ErrorKind::BlockTooLarge,
                                block: Some(block_index),
                                bit: Some(at),
                            },
                        ));
                    }
                    lookahead = (lookahead * 2).max(data.len() + 1).min(MAX_ITEM_BYTES);
                    match item {
                        Ok(Item::Block(b)) => syms = b.syms,
                        Ok(Item::End(_)) => {}
                        Err((_, s)) => syms = s,
                    }
                    continue;
                }
                bit += used;
                src.release(bit / 8);
                match item {
                    Ok(Item::End(stored)) => {
                        if stored != combined {
                            return Err((
                                None,
                                Error {
                                    kind: ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    },
                                    block: Some(block_index),
                                    bit: Some(at),
                                },
                            ));
                        }
                        bit = bit.div_ceil(8) * 8;
                        state = ChainState::Header { first: false };
                    }
                    Ok(Item::Block(symbols)) => {
                        *fallback_blocks += 1;
                        let crc = symbols.crc;
                        out.clear();
                        decode_block(&symbols, kernels, &mut scratch, &mut out).map_err(
                            |kind| {
                                (
                                    None,
                                    Error {
                                        kind,
                                        block: Some(block_index),
                                        bit: Some(at),
                                    },
                                )
                            },
                        )?;
                        sink(&out);
                        syms = symbols.syms;
                        state = ChainState::Stream {
                            level,
                            combined: combined.rotate_left(1) ^ crc,
                        };
                        block_index += 1;
                    }
                    Err((kind, _)) => {
                        return Err((
                            None,
                            Error {
                                kind,
                                block: Some(block_index),
                                bit: Some(at),
                            },
                        ));
                    }
                }
            }
        }
    }
}
