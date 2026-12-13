//! Starvation-triggered opportunistic speculative entropy helping (`IdleHelp`)
//! with incremental streaming `BLOCK_MAGIC`-only discovery, cheap header pre-filtering,
//! and two-stage self-certified early `end_bit` publication.
//!
//! Zero `unsafe` code (`#![forbid(unsafe_code)]`), zero edits to repository `src/`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, Symbols, BLOCK_MAGIC, END_MAGIC};
use crate::{bwt, decode_owned, Error, ErrorKind, Kernels, Scratch};

/// Minimum decoded block size whose buffer is recycled into the shared LIFO pool
/// (matching `src/parallel.rs::POOLED_FROM`).
const POOLED_FROM: usize = 64 << 10;

/// Streaming feeder chunk queue depth (matching `src/parallel.rs::INPUT_QUEUE`).
const INPUT_QUEUE: usize = 2;

/// Lookahead window cap for the authoritative serial fallback path (matching `src/stream.rs`).
const LOOKAHEAD: usize = 2 << 20;
const MAX_ITEM: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpMode {
    /// H1: Idle workers run entropy acquisition and hand `Symbols` back to the scanner
    /// (isolates scanner offloading while keeping cross-core `Vec<u16>` handover).
    ScanOnly,
    /// H2: Idle workers run Stage 1 (entropy + `end_bit` self-certification), publish ONLY
    /// a 24-byte `EntropyDone` certificate so the chain validator advances immediately,
    /// then immediately run Stage 2 (MTF + BWT + RLE1 + CRC) in-core on L1/L2-warm local
    /// `syms` (zero cross-core `Vec<u16>` handover).
    TwoStage,
}

#[derive(Clone, Copy, Debug)]
pub struct HelpConfig {
    pub mode: HelpMode,
    pub workers: usize,
    pub slots: usize,
    pub ready_bytes_cap: usize,
    /// Trigger speculative helping when `jobs.len() <= trigger_jobs_le`
    /// (`0` = strictly starvation-triggered; `1` = proactive low-water).
    pub trigger_jobs_le: usize,
    /// Compressed bytes scanned per incremental `BLOCK_MAGIC` discovery batch.
    pub discover_batch_bytes: usize,
    /// Maximum compressed lookahead ahead of the authoritative chain validator.
    pub horizon_bytes: usize,
    /// Maximum active speculative entries (`entries.len()`).
    pub max_spec_entries: usize,
    /// Streaming read chunk size for `impl Read` mode (4 MiB matches `BzReader::CHUNK`).
    pub read_chunk_bytes: usize,
}

impl HelpConfig {
    pub fn default_for(mode: HelpMode, workers: usize, slots: usize) -> Self {
        let w = workers.max(1);
        let s = slots.max(w);
        Self {
            mode,
            workers: w,
            slots: s,
            ready_bytes_cap: crate::parallel::READY_BYTES,
            trigger_jobs_le: 0,
            discover_batch_bytes: 256 << 10,
            horizon_bytes: 2 << 20,
            max_spec_entries: s,
            read_chunk_bytes: 4 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HelpStats {
    pub blocks_total: u64,
    pub blocks_serial_scanned: u64,
    pub blocks_spec_helped: u64,
    pub blocks_spec_twostage_hit_inbwt: u64,
    pub blocks_spec_twostage_hit_ready: u64,
    pub blocks_spec_waited_entropy: u64,
    pub magic_discover_batches: u64,
    pub magic_discover_bytes: u64,
    pub magic_discover_ns: u64,
    pub magic_hits: u64,
    pub prefilter_rejected: u64,
    pub endcert_rejected: u64,
    pub chunk_overrun_skipped: u64,
    pub false_bwt_wasted: u64,
    pub level_mismatch_evicted: u64,
    pub stale_evicted: u64,
    pub syms_handover_bytes: u64,
    pub syms_local_retained_bytes: u64,
    pub empty_wait_ns: u64,
    pub empty_wait_events: u64,
    pub spec_discover_wait_ns: u64,
}

// ---------------------------------------------------------------------------
// Fast portable BLOCK_MAGIC-only stride-4 finder + 15 ns header pre-filter
// ---------------------------------------------------------------------------

/// The 32 `(u16_ne, d)` patterns for `BLOCK_MAGIC` (`d = 32` down to `1` so
/// confirmed bit positions come out strictly ascending without sorting).
const fn block_patterns() -> [(u16, u8); 32] {
    let mut p = [(0u16, 0u8); 32];
    let mut i = 0;
    while i < 32 {
        let d = (32 - i) as u8;
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = (u16::from_ne_bytes(b.to_be_bytes()), d);
        i += 1;
    }
    p
}

const BLOCK_PATTERNS: [(u16, u8); 32] = block_patterns();

/// `8 KiB` bitset holding ONLY the 32 `BLOCK_MAGIC` 16-bit windows (half the false-hit
/// rate of `pooled.rs`, which also inserts 32 unused `END_MAGIC` windows).
const fn block_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = BLOCK_PATTERNS[i].0 as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static BLOCK_BITSET: [u64; 1024] = block_bitset();

#[inline(always)]
fn hit_block(u: u16) -> u64 {
    let u = u as usize;
    (BLOCK_BITSET[u >> 6] >> (u & 63)) & 1
}

/// Read 48 bits starting at `bit` inside `data`, or `None` if past the end.
#[inline(always)]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let rem = data.len() - p;
    if rem >= 8 {
        let w = u64::from_be_bytes(data[p..p + 8].try_into().unwrap());
        Some((w << (bit & 7)) >> 16)
    } else {
        let mut buf = [0u8; 8];
        buf[..rem].copy_from_slice(&data[p..p + rem]);
        Some((u64::from_be_bytes(buf) << (bit & 7)) >> 16)
    }
}

#[cold]
#[inline(never)]
fn confirm_block(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    let q_bits = (q as u64) * 8;
    for &(pat, d) in &BLOCK_PATTERNS {
        if pat == u {
            let bit = q_bits - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// Last valid stride-4 probe offset `q` (`q + 2 <= len`, `q % 4 == 0`), or 0.
#[inline(always)]
fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Find every `BLOCK_MAGIC` in `data` whose stride-4 owner probe `q` lies in `(from, to]`
/// (aligned to multiples of 4), returning local bit offsets in strictly ascending order.
/// Covers every start bit `b` with `4 * (1 + b / 32) in (from, to]`, i.e. `b in [8*from, 8*to)`.
pub fn find_block_magics_fast(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    let from = (from / 4) * 4;
    let to = ((to.min(data.len())) / 4) * 4;
    let to = to.min(last_probe(data.len()));
    let mut q = from + 4;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit_block(w0 as u16)
            | hit_block((w0 >> 32) as u16)
            | hit_block(w1 as u16)
            | hit_block((w1 >> 32) as u16)
            | hit_block(w2 as u16)
            | hit_block((w2 >> 32) as u16)
            | hit_block(w3 as u16)
            | hit_block((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit_block(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm_block(data, at, out);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit_block(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_block(data, q, out);
        }
        q += 4;
    }
}

/// If `bit` is byte-aligned and immediately preceded by `BZh1`..`BZh9`, return that level.
#[inline(always)]
fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    let p = (bit / 8) as usize;
    match data.get(p - 4..p)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

/// Cheap ~15 ns header sanity certificate before touching `ScanScratch` / Huffman tables.
/// Rejects >99% of random false `BLOCK_MAGIC` hits without any heap/table work.
#[inline]
pub fn header_plausible(data: &[u8], bit: u64, level: u32) -> bool {
    let total_bits = (data.len() as u64) * 8;
    // Need at least 48 (magic) + 32 (crc) + 1 (rand) + 24 (orig_ptr) + 16 (in_use16) + 16 + 3 + 15 = 155 bits
    if bit.saturating_add(155) > total_bits {
        return false;
    }
    let mut br = Bits::at(data, bit + 48);
    let _crc = br.bits(32);
    if br.bits(1) != 0 {
        return false; // randomised blocks refused by production
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level.clamp(1, 9);
    if orig_ptr >= max_len {
        return false;
    }
    let in_use16 = br.bits(16);
    if in_use16 == 0 {
        return false;
    }
    let groups16 = in_use16.count_ones();
    let mut any_sym = false;
    for _ in 0..groups16 {
        if br.bits(16) != 0 {
            any_sym = true;
        }
    }
    if !any_sym {
        return false;
    }
    let n_groups = br.bits(3);
    if !(2..=6).contains(&n_groups) {
        return false;
    }
    let n_sel = br.bits(15);
    if !(1..=18_002).contains(&n_sel) {
        return false;
    }
    !br.overran()
}

/// Self-certify `end_bit`: a real block's `EOB` is immediately followed by either
/// `BLOCK_MAGIC` (another block in the stream) or `END_MAGIC` (stream end).
#[inline(always)]
fn end_bit_certified(data: &[u8], end_bit: u64) -> bool {
    matches!(read48(data, end_bit), Some(BLOCK_MAGIC) | Some(END_MAGIC))
}

// ---------------------------------------------------------------------------
// Shared streaming input window (supports both zero-copy &[u8] and impl Read)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Chunk {
    base_byte: u64,
    data: Arc<Vec<u8>>,
}

struct InputState {
    chunks: VecDeque<Chunk>,
    spares: Vec<Vec<u8>>,
    eof: bool,
    cancelled: bool,
    read_err: Option<io::Error>,
    released_byte: u64,
    total_fed_bytes: u64,
    /// High-water byte offset required by the authoritative scanner's current `view(from, want)`:
    /// feeder never blocks while `total_fed_bytes < want_end_byte` (prevents backpressure deadlock
    /// when a block or lookahead exceeds `INPUT_QUEUE * read_chunk_bytes`).
    want_end_byte: u64,
}

struct SharedInput {
    mu: Mutex<InputState>,
    cv: Condvar,
}

impl SharedInput {
    fn new() -> Self {
        Self {
            mu: Mutex::new(InputState {
                chunks: VecDeque::new(),
                spares: Vec::new(),
                eof: false,
                cancelled: false,
                read_err: None,
                released_byte: 0,
                total_fed_bytes: 0,
                want_end_byte: 0,
            }),
            cv: Condvar::new(),
        }
    }

    fn take_spare(&self, cap: usize) -> Vec<u8> {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = st.spares.pop().unwrap_or_default();
        if v.capacity() < cap {
            v = vec![0u8; cap];
        } else {
            v.resize(cap, 0);
        }
        v
    }

    fn push_chunk(&self, data: Vec<u8>) -> bool {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        while st.chunks.len() >= INPUT_QUEUE + 1
            && st.total_fed_bytes >= st.want_end_byte
            && !st.cancelled
        {
            st = self.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        if st.cancelled {
            return false;
        }
        let base_byte = st.total_fed_bytes;
        st.total_fed_bytes += data.len() as u64;
        st.chunks.push_back(Chunk {
            base_byte,
            data: Arc::new(data),
        });
        self.cv.notify_all();
        true
    }

    fn finish_eof(&self) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.eof = true;
        self.cv.notify_all();
    }

    fn fail_read(&self, err: io::Error) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.read_err = Some(err);
        st.eof = true;
        self.cv.notify_all();
    }

    fn cancel(&self) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.cancelled = true;
        self.cv.notify_all();
    }

    fn release(&self, upto: u64) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if upto <= st.released_byte {
            return;
        }
        st.released_byte = upto;
        let mut freed = false;
        while let Some(front) = st.chunks.front() {
            if front.base_byte + front.data.len() as u64 <= upto {
                let old = st.chunks.pop_front().unwrap();
                if let Ok(v) = Arc::try_unwrap(old.data) {
                    if st.spares.len() < INPUT_QUEUE + 2 {
                        st.spares.push(v);
                    }
                }
                freed = true;
            } else {
                break;
            }
        }
        if freed {
            self.cv.notify_all();
        }
    }

    /// Snapshot the chunk covering `byte_pos` (if currently buffered, non-blocking).
    fn chunk_at_nonblocking(&self, byte_pos: u64) -> Option<Chunk> {
        let st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        for c in &st.chunks {
            let end = c.base_byte + c.data.len() as u64;
            if byte_pos < end {
                return Some(c.clone());
            }
        }
        None
    }
}

/// Authoritative streaming source for `ChainScanner` over `SharedInput`:
/// zero-copy fast path whenever `[from, from + want)` fits inside one `Arc<Vec<u8>>` chunk,
/// with bounded seam stitching only for the `< 0.7%` of blocks straddling a 4 MiB boundary.
struct ChunkSource {
    input: Arc<SharedInput>,
    active: Option<Chunk>,
    stitch: Vec<u8>,
    stitch_base: u64,
    using_stitch: bool,
}

impl ChunkSource {
    fn new(input: Arc<SharedInput>) -> Self {
        Self {
            input,
            active: None,
            stitch: Vec::new(),
            stitch_base: 0,
            using_stitch: false,
        }
    }

    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        self.using_stitch = false;
        let need_abs = from.saturating_add(want as u64);
        let mut st = self.input.mu.lock().unwrap_or_else(|e| e.into_inner());
        if need_abs > st.want_end_byte {
            st.want_end_byte = need_abs;
            self.input.cv.notify_all();
        }
        loop {
            if st.cancelled {
                return Err(ErrorKind::Cancelled);
            }
            let avail = st.total_fed_bytes.saturating_sub(from);
            if avail >= want as u64 || st.eof {
                if st.read_err.is_some() && avail == 0 {
                    return Err(ErrorKind::Cancelled);
                }
                // Check if a single chunk covers `[from, from + min(want, avail))`.
                let need_end = from + avail.min(want as u64);
                let mut single: Option<Chunk> = None;
                for c in &st.chunks {
                    let c_end = c.base_byte + c.data.len() as u64;
                    if from >= c.base_byte && from < c_end {
                        if need_end <= c_end || st.chunks.len() == 1 {
                            single = Some(c.clone());
                        }
                        break;
                    }
                }
                let eof = st.eof;
                if let Some(c) = single {
                    let off = (from - c.base_byte) as usize;
                    let c_end = c.base_byte + c.data.len() as u64;
                    let is_eof = eof && c_end >= st.total_fed_bytes;
                    drop(st);
                    self.active = Some(c);
                    return Ok((&self.active.as_ref().unwrap().data[off..], is_eof));
                }
                if avail == 0 {
                    drop(st);
                    self.stitch.clear();
                    self.using_stitch = true;
                    return Ok((&self.stitch[..], eof));
                }
                // Rare seam stitch across 2+ chunks (<0.7% of blocks at 4 MiB chunks).
                self.stitch.clear();
                self.stitch_base = from;
                let mut cur = from;
                let target = from + avail.min((want as u64).max(LOOKAHEAD as u64));
                for c in &st.chunks {
                    let c_end = c.base_byte + c.data.len() as u64;
                    if c_end <= cur {
                        continue;
                    }
                    if c.base_byte >= target {
                        break;
                    }
                    let lo = (cur - c.base_byte) as usize;
                    let hi = (target.min(c_end) - c.base_byte) as usize;
                    self.stitch.extend_from_slice(&c.data[lo..hi]);
                    cur = c.base_byte + hi as u64;
                    if cur >= target {
                        break;
                    }
                }
                let is_eof = eof && cur >= st.total_fed_bytes;
                drop(st);
                self.using_stitch = true;
                return Ok((&self.stitch[..], is_eof));
            }
            st = self.input.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn release(&mut self, upto: u64) {
        self.active = None;
        self.input.release(upto);
    }
}

/// Zero-copy slice view backing `decode_slice_into`.
enum Backing<'a> {
    Slice(&'a [u8]),
    Stream(Arc<SharedInput>),
}

/// View of a compressed byte slice for speculative discovery / Stage 1 scan.
enum SpecSlice<'a> {
    Borrowed(&'a [u8]),
    OwnedChunk(Chunk),
}

impl SpecSlice<'_> {
    #[inline(always)]
    fn base_byte(&self) -> u64 {
        match self {
            SpecSlice::Borrowed(_) => 0,
            SpecSlice::OwnedChunk(c) => c.base_byte,
        }
    }
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        match self {
            SpecSlice::Borrowed(s) => s,
            SpecSlice::OwnedChunk(c) => &c.data,
        }
    }
}

// ---------------------------------------------------------------------------
// ReadyBoard (ordered delivery ring + READY_BYTES cap + LIFO recycled pools)
// ---------------------------------------------------------------------------

type Res = Result<Vec<u8>, Error>;

struct ReadyState {
    ring: Vec<Option<(u64, Res)>>,
    over: BTreeMap<u64, Res>,
    len: usize,
    ready_bytes: usize,
    taken: u64,
    issued: u64,
    eof_place: Option<u64>,
    chain_err: Option<(u64, Error)>,
    cancelled: bool,
    free_out: Vec<Vec<u8>>,
    free_syms: Vec<Vec<u16>>,
}

struct ReadyBoard {
    slots: u64,
    cap_bytes: usize,
    cap_floor: u64,
    mu: Mutex<ReadyState>,
    for_reader: Condvar,
    for_scanner: Condvar,
}

impl ReadyBoard {
    fn new(slots: usize, workers: usize, cap_bytes: usize) -> Self {
        let n = slots.max(1).next_power_of_two();
        Self {
            slots: slots.max(1) as u64,
            cap_bytes,
            cap_floor: (workers.max(1) + 2) as u64,
            mu: Mutex::new(ReadyState {
                ring: (0..n).map(|_| None).collect(),
                over: BTreeMap::new(),
                len: 0,
                ready_bytes: 0,
                taken: 0,
                issued: 0,
                eof_place: None,
                chain_err: None,
                cancelled: false,
                free_out: Vec::new(),
                free_syms: Vec::new(),
            }),
            for_reader: Condvar::new(),
            for_scanner: Condvar::new(),
        }
    }

    #[inline(always)]
    fn slot_idx(ring_len: usize, place: u64) -> usize {
        (place as usize) & (ring_len - 1)
    }

    fn insert_locked(st: &mut ReadyState, place: u64, res: Res) {
        let sz = res.as_ref().map_or(0, Vec::len);
        let idx = Self::slot_idx(st.ring.len(), place);
        if let Some((p, old)) = &st.ring[idx] {
            if *p == place {
                st.ready_bytes -= old.as_ref().map_or(0, Vec::len);
                st.len -= 1;
                st.ring[idx] = None;
            }
        } else if let Some(old) = st.over.remove(&place) {
            st.ready_bytes -= old.as_ref().map_or(0, Vec::len);
            st.len -= 1;
        }
        st.ready_bytes += sz;
        st.len += 1;
        if st.ring[idx].is_none() {
            st.ring[idx] = Some((place, res));
        } else {
            st.over.insert(place, res);
        }
    }

    fn remove_locked(st: &mut ReadyState, place: u64) -> Option<Res> {
        let idx = Self::slot_idx(st.ring.len(), place);
        let res = if st.ring[idx].as_ref().is_some_and(|(p, _)| *p == place) {
            st.ring[idx].take().map(|(_, r)| r)
        } else {
            st.over.remove(&place)
        }?;
        st.len -= 1;
        st.ready_bytes -= res.as_ref().map_or(0, Vec::len);
        Some(res)
    }

    fn wait_for_issue_slot(&self) -> Option<(u64, Vec<u16>)> {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if st.cancelled {
                return None;
            }
            let inflight = st.issued.saturating_sub(st.taken);
            let slots_full = inflight >= self.slots;
            let bytes_capped = st.ready_bytes >= self.cap_bytes && inflight >= self.cap_floor;
            if !slots_full && !bytes_capped {
                let place = st.issued;
                let syms = st.free_syms.pop().unwrap_or_default();
                return Some((place, syms));
            }
            st = self.for_scanner.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn commit_issued(&self, place: u64) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        debug_assert_eq!(st.issued, place);
        st.issued = place + 1;
    }

    fn can_speculate(&self, spec_inflight: usize, max_spec: usize) -> bool {
        let st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if st.cancelled {
            return false;
        }
        if spec_inflight >= max_spec {
            return false;
        }
        let inflight = st.issued.saturating_sub(st.taken);
        if inflight + (spec_inflight as u64) >= self.slots {
            return false;
        }
        if st.ready_bytes >= self.cap_bytes && inflight >= self.cap_floor {
            return false;
        }
        true
    }

    fn take_out_buf(&self) -> Option<Vec<u8>> {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.free_out.pop()
    }

    fn recycle_out_buf(&self, v: Vec<u8>) {
        if v.capacity() < POOLED_FROM {
            return;
        }
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if (st.free_out.len() as u64) < self.slots {
            st.free_out.push(v);
        }
    }

    fn recycle_syms_buf(&self, s: Vec<u16>) {
        if s.capacity() == 0 {
            return;
        }
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if (st.free_syms.len() as u64) < self.slots {
            st.free_syms.push(s);
        }
    }

    fn deliver(&self, place: u64, res: Res) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if st.cancelled {
            if let Ok(v) = res {
                if v.capacity() >= POOLED_FROM && (st.free_out.len() as u64) < self.slots {
                    st.free_out.push(v);
                }
            }
            return;
        }
        Self::insert_locked(&mut st, place, res);
        let wake_reader = st.taken == place;
        drop(st);
        if wake_reader {
            self.for_reader.notify_one();
        }
    }

    fn finish_eof(&self, total_blocks: u64) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.eof_place = Some(total_blocks);
        self.for_reader.notify_all();
    }

    fn finish_err(&self, err_place: u64, err: Error) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if st.chain_err.is_none() {
            st.chain_err = Some((err_place, err));
        }
        self.for_reader.notify_all();
    }

    fn cancel(&self) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.cancelled = true;
        self.for_reader.notify_all();
        self.for_scanner.notify_all();
    }

    /// Take the next block in stream order; returns `Ok(None)` at clean EOF.
    /// Hands back the previous block's buffer `prev` for LIFO reuse.
    fn take_next(&self, prev: Option<Vec<u8>>) -> Result<Option<Vec<u8>>, Error> {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = prev {
            if v.capacity() >= POOLED_FROM && (st.free_out.len() as u64) < self.slots {
                st.free_out.push(v);
            }
        }
        loop {
            let p = st.taken;
            if let Some(res) = Self::remove_locked(&mut st, p) {
                st.taken = p + 1;
                self.for_scanner.notify_one();
                return match res {
                    Ok(v) => Ok(Some(v)),
                    Err(e) => {
                        st.cancelled = true;
                        self.for_scanner.notify_all();
                        Err(e)
                    }
                };
            }
            if let Some((ep, _)) = &st.chain_err {
                if p >= *ep {
                    let (_, err) = st.chain_err.take().unwrap();
                    st.cancelled = true;
                    self.for_scanner.notify_all();
                    return Err(err);
                }
            }
            if let Some(eof_p) = st.eof_place {
                if p >= eof_p {
                    return Ok(None);
                }
            }
            st = self.for_reader.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }
}

// ---------------------------------------------------------------------------
// Authoritative Jobs queue + SpecBoard (24B Early-End-Bit Certificate Engine)
// ---------------------------------------------------------------------------

struct Job {
    place: u64,
    bit: u64,
    symbols: Symbols,
}

struct JobQueueState {
    q: VecDeque<Job>,
    closed: bool,
    waiting: usize,
    /// Bumped whenever new work or new speculative candidates/chunks become available
    /// so sleeping idle workers wake promptly without polling.
    epoch: u64,
}

struct Jobs {
    mu: Mutex<JobQueueState>,
    cv: Condvar,
}

impl Jobs {
    fn new() -> Self {
        Self {
            mu: Mutex::new(JobQueueState {
                q: VecDeque::new(),
                closed: false,
                waiting: 0,
                epoch: 0,
            }),
            cv: Condvar::new(),
        }
    }

    fn push(&self, job: Job) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.q.push_back(job);
        st.epoch = st.epoch.wrapping_add(1);
        let wake = st.waiting > 0;
        drop(st);
        if wake {
            self.cv.notify_one();
        }
    }

    fn wake_spec_workers(&self) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.epoch = st.epoch.wrapping_add(1);
        let wake = st.waiting > 0;
        drop(st);
        if wake {
            self.cv.notify_all();
        }
    }

    fn close(&self) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        st.closed = true;
        st.epoch = st.epoch.wrapping_add(1);
        self.cv.notify_all();
    }

    /// Pop a job if present AND report current queue length + closed status + wake epoch.
    fn try_pop(&self) -> (Option<Job>, usize, bool, u64) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        let job = st.q.pop_front();
        (job, st.q.len(), st.closed, st.epoch)
    }

    /// Wait until a job arrives, queue closes, or `epoch` advances past `seen_epoch`.
    fn wait_for_change(&self, seen_epoch: u64) -> (Option<Job>, bool) {
        let mut st = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(j) = st.q.pop_front() {
                return (Some(j), false);
            }
            if st.closed {
                return (None, true);
            }
            if st.epoch != seen_epoch {
                return (None, false);
            }
            st.waiting += 1;
            st = self.cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.waiting -= 1;
        }
    }
}

struct Cand {
    global_bit: u64,
    guessed_level: u32,
    chunk: Option<Chunk>,
}

enum SpecEntry {
    /// Stage 1 running (entropy acquisition + end_bit self-certification).
    InEntropy,
    /// H1: Stage 1 succeeded; carries `Symbols` back to the scanner.
    ReadySymbols {
        end_bit: u64,
        level: u32,
        symbols: Symbols,
    },
    /// H2: Stage 1 succeeded; 24-byte certificate published; Stage 2 running in-core.
    InBwt {
        end_bit: u64,
        level: u32,
        crc: u32,
        assigned_place: Option<u64>,
        discarded: bool,
    },
    /// H2: Stage 2 completed before the chain validator reached `global_bit`.
    BlockReady {
        end_bit: u64,
        level: u32,
        crc: u32,
        res: Result<Vec<u8>, ErrorKind>,
    },
    /// Stage 1 failed header/Huffman/overrun/end_bit self-certification.
    Failed,
}

struct SpecBoardState {
    discover_byte: u64,
    cands: VecDeque<Cand>,
    entries: BTreeMap<u64, SpecEntry>,
    spec_inflight: usize,
    stop: bool,
}

struct AtomicStats {
    blocks_total: AtomicU64,
    blocks_serial_scanned: AtomicU64,
    blocks_spec_helped: AtomicU64,
    blocks_spec_twostage_hit_inbwt: AtomicU64,
    blocks_spec_twostage_hit_ready: AtomicU64,
    blocks_spec_waited_entropy: AtomicU64,
    magic_discover_batches: AtomicU64,
    magic_discover_bytes: AtomicU64,
    magic_discover_ns: AtomicU64,
    magic_hits: AtomicU64,
    prefilter_rejected: AtomicU64,
    endcert_rejected: AtomicU64,
    chunk_overrun_skipped: AtomicU64,
    false_bwt_wasted: AtomicU64,
    level_mismatch_evicted: AtomicU64,
    stale_evicted: AtomicU64,
    syms_handover_bytes: AtomicU64,
    syms_local_retained_bytes: AtomicU64,
    empty_wait_ns: AtomicU64,
    empty_wait_events: AtomicU64,
    spec_discover_wait_ns: AtomicU64,
}

impl Default for AtomicStats {
    fn default() -> Self {
        Self {
            blocks_total: AtomicU64::new(0),
            blocks_serial_scanned: AtomicU64::new(0),
            blocks_spec_helped: AtomicU64::new(0),
            blocks_spec_twostage_hit_inbwt: AtomicU64::new(0),
            blocks_spec_twostage_hit_ready: AtomicU64::new(0),
            blocks_spec_waited_entropy: AtomicU64::new(0),
            magic_discover_batches: AtomicU64::new(0),
            magic_discover_bytes: AtomicU64::new(0),
            magic_discover_ns: AtomicU64::new(0),
            magic_hits: AtomicU64::new(0),
            prefilter_rejected: AtomicU64::new(0),
            endcert_rejected: AtomicU64::new(0),
            chunk_overrun_skipped: AtomicU64::new(0),
            false_bwt_wasted: AtomicU64::new(0),
            level_mismatch_evicted: AtomicU64::new(0),
            stale_evicted: AtomicU64::new(0),
            syms_handover_bytes: AtomicU64::new(0),
            syms_local_retained_bytes: AtomicU64::new(0),
            empty_wait_ns: AtomicU64::new(0),
            empty_wait_events: AtomicU64::new(0),
            spec_discover_wait_ns: AtomicU64::new(0),
        }
    }
}

impl AtomicStats {
    fn snapshot(&self) -> HelpStats {
        HelpStats {
            blocks_total: self.blocks_total.load(Ordering::Relaxed),
            blocks_serial_scanned: self.blocks_serial_scanned.load(Ordering::Relaxed),
            blocks_spec_helped: self.blocks_spec_helped.load(Ordering::Relaxed),
            blocks_spec_twostage_hit_inbwt: self
                .blocks_spec_twostage_hit_inbwt
                .load(Ordering::Relaxed),
            blocks_spec_twostage_hit_ready: self
                .blocks_spec_twostage_hit_ready
                .load(Ordering::Relaxed),
            blocks_spec_waited_entropy: self.blocks_spec_waited_entropy.load(Ordering::Relaxed),
            magic_discover_batches: self.magic_discover_batches.load(Ordering::Relaxed),
            magic_discover_bytes: self.magic_discover_bytes.load(Ordering::Relaxed),
            magic_discover_ns: self.magic_discover_ns.load(Ordering::Relaxed),
            magic_hits: self.magic_hits.load(Ordering::Relaxed),
            prefilter_rejected: self.prefilter_rejected.load(Ordering::Relaxed),
            endcert_rejected: self.endcert_rejected.load(Ordering::Relaxed),
            chunk_overrun_skipped: self.chunk_overrun_skipped.load(Ordering::Relaxed),
            false_bwt_wasted: self.false_bwt_wasted.load(Ordering::Relaxed),
            level_mismatch_evicted: self.level_mismatch_evicted.load(Ordering::Relaxed),
            stale_evicted: self.stale_evicted.load(Ordering::Relaxed),
            syms_handover_bytes: self.syms_handover_bytes.load(Ordering::Relaxed),
            syms_local_retained_bytes: self.syms_local_retained_bytes.load(Ordering::Relaxed),
            empty_wait_ns: self.empty_wait_ns.load(Ordering::Relaxed),
            empty_wait_events: self.empty_wait_events.load(Ordering::Relaxed),
            spec_discover_wait_ns: self.spec_discover_wait_ns.load(Ordering::Relaxed),
        }
    }
}

struct Shared<'a> {
    cfg: HelpConfig,
    backing: Backing<'a>,
    ready: ReadyBoard,
    jobs: Jobs,
    scanner_bit: AtomicU64,
    active_level: AtomicU32,
    spec_inflight_approx: AtomicUsize,
    spec_mu: Mutex<SpecBoardState>,
    spec_cv: Condvar,
    stats: AtomicStats,
}

enum SpecTask {
    Claimed(Cand),
    Discover {
        chunk: Option<Chunk>,
        base_byte: u64,
        from_local: usize,
        to_local: usize,
        active_level: u32,
    },
    None,
}

impl<'a> Shared<'a> {
    fn new(cfg: HelpConfig, backing: Backing<'a>) -> Self {
        Self {
            ready: ReadyBoard::new(cfg.slots, cfg.workers, cfg.ready_bytes_cap),
            jobs: Jobs::new(),
            scanner_bit: AtomicU64::new(0),
            active_level: AtomicU32::new(9),
            spec_inflight_approx: AtomicUsize::new(0),
            spec_mu: Mutex::new(SpecBoardState {
                discover_byte: 4,
                cands: VecDeque::new(),
                entries: BTreeMap::new(),
                spec_inflight: 0,
                stop: false,
            }),
            spec_cv: Condvar::new(),
            stats: AtomicStats::default(),
            cfg,
            backing,
        }
    }

    fn halt(&self) {
        self.ready.cancel();
        self.jobs.close();
        if let Backing::Stream(ref inp) = self.backing {
            inp.cancel();
        }
        let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
        sp.stop = true;
        self.spec_cv.notify_all();
    }

    /// Evict speculative entries strictly behind `cur_bit` (false magics inside a real
    /// block's payload), recycling any already-allocated output/symbol buffers immediately.
    fn evict_before(&self, cur_bit: u64) {
        let mut to_recycle_out: Vec<Vec<u8>> = Vec::new();
        let mut to_recycle_syms: Vec<Vec<u16>> = Vec::new();
        let mut evicted = 0u64;
        {
            let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
            while let Some(front) = sp.cands.front() {
                if front.global_bit < cur_bit {
                    sp.cands.pop_front();
                } else {
                    break;
                }
            }
            let stale_keys: Vec<u64> = sp.entries.range(..cur_bit).map(|(&k, _)| k).collect();
            for k in stale_keys {
                match sp.entries.get_mut(&k) {
                    Some(SpecEntry::InBwt {
                        assigned_place: None,
                        discarded,
                        ..
                    }) => {
                        *discarded = true;
                        evicted += 1;
                    }
                    Some(SpecEntry::InBwt {
                        assigned_place: Some(_),
                        ..
                    }) => {
                        // Already committed to an ordered place; leave for worker to finish.
                    }
                    _ => {
                        if let Some(entry) = sp.entries.remove(&k) {
                            match entry {
                                SpecEntry::ReadySymbols { symbols, .. } => {
                                    to_recycle_syms.push(symbols.syms);
                                    sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                                    evicted += 1;
                                }
                                SpecEntry::BlockReady { res, .. } => {
                                    if let Ok(v) = res {
                                        to_recycle_out.push(v);
                                    }
                                    sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                                    evicted += 1;
                                }
                                SpecEntry::InEntropy => {
                                    // Worker will see `global_bit < scanner_bit` and discard.
                                    evicted += 1;
                                }
                                SpecEntry::Failed => {}
                                SpecEntry::InBwt { .. } => unreachable!(),
                            }
                        }
                    }
                }
            }
            self.spec_inflight_approx
                .store(sp.spec_inflight, Ordering::Relaxed);
        }
        if evicted > 0 {
            self.stats.stale_evicted.fetch_add(evicted, Ordering::Relaxed);
        }
        for v in to_recycle_out {
            self.ready.recycle_out_buf(v);
        }
        for s in to_recycle_syms {
            self.ready.recycle_syms_buf(s);
        }
    }

    /// Try to claim a ready candidate or reserve a `discover_batch_bytes` slice to scan for `BLOCK_MAGIC`.
    fn try_get_spec_task(&self) -> SpecTask {
        let inflight_est = self.spec_inflight_approx.load(Ordering::Relaxed);
        if !self.ready.can_speculate(inflight_est, self.cfg.max_spec_entries) {
            return SpecTask::None;
        }
        let cur_bit = self.scanner_bit.load(Ordering::Acquire);
        let cur_byte = cur_bit / 8;
        let horizon_end = cur_byte.saturating_add(self.cfg.horizon_bytes as u64);

        let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
        if sp.stop {
            return SpecTask::None;
        }
        if !self
            .ready
            .can_speculate(sp.spec_inflight, self.cfg.max_spec_entries)
        {
            return SpecTask::None;
        }

        // Fast-path: pop an already-discovered candidate strictly ahead of `cur_bit`.
        while let Some(cand) = sp.cands.pop_front() {
            if cand.global_bit <= cur_bit {
                continue;
            }
            if cand.global_bit / 8 > horizon_end {
                // Put back and stop: past lookahead horizon.
                sp.cands.push_front(cand);
                return SpecTask::None;
            }
            if sp.entries.contains_key(&cand.global_bit) {
                continue;
            }
            sp.entries.insert(cand.global_bit, SpecEntry::InEntropy);
            sp.spec_inflight += 1;
            self.spec_inflight_approx
                .store(sp.spec_inflight, Ordering::Relaxed);
            return SpecTask::Claimed(cand);
        }

        // No queued candidates: reserve one incremental discovery slice within horizon.
        let start_byte = sp.discover_byte.max(cur_byte.saturating_add(4));
        if start_byte >= horizon_end {
            return SpecTask::None;
        }
        let active_level = self.active_level.load(Ordering::Acquire);
        match &self.backing {
            Backing::Slice(data) => {
                let len = data.len() as u64;
                if start_byte >= len {
                    return SpecTask::None;
                }
                let from_aligned = ((start_byte / 4) * 4) as usize;
                let end_byte = start_byte
                    .saturating_add(self.cfg.discover_batch_bytes as u64)
                    .min(horizon_end)
                    .min(len);
                let to_aligned = (((end_byte as usize) / 4) * 4).max(from_aligned);
                if to_aligned <= from_aligned {
                    sp.discover_byte = end_byte.max(sp.discover_byte + 4);
                    return SpecTask::None;
                }
                sp.discover_byte = to_aligned as u64;
                SpecTask::Discover {
                    chunk: None,
                    base_byte: 0,
                    from_local: from_aligned,
                    to_local: to_aligned,
                    active_level,
                }
            }
            Backing::Stream(inp) => {
                let Some(chunk) = inp.chunk_at_nonblocking(start_byte) else {
                    return SpecTask::None;
                };
                let c_start = start_byte.max(chunk.base_byte);
                let c_end = chunk.base_byte + chunk.data.len() as u64;
                if c_start >= c_end || c_start >= horizon_end {
                    return SpecTask::None;
                }
                let from_local = (((c_start - chunk.base_byte) / 4) * 4) as usize;
                let end_byte = c_start
                    .saturating_add(self.cfg.discover_batch_bytes as u64)
                    .min(horizon_end)
                    .min(c_end);
                let to_local = ((((end_byte - chunk.base_byte) as usize) / 4) * 4).max(from_local);
                if to_local <= from_local {
                    // Advance past end of this chunk so next attempt moves to next chunk.
                    sp.discover_byte = c_end;
                    return SpecTask::None;
                }
                sp.discover_byte = chunk.base_byte + to_local as u64;
                SpecTask::Discover {
                    base_byte: chunk.base_byte,
                    chunk: Some(chunk),
                    from_local,
                    to_local,
                    active_level,
                }
            }
        }
    }

    /// Execute one speculative candidate (Stage 1, and in `TwoStage` immediately Stage 2 in-core).
    fn execute_spec_candidate(
        &self,
        cand: Cand,
        k: Kernels,
        scan_scratch: &mut ScanScratch,
        bwt_scratch: &mut Scratch<bwt::OpenCells>,
        local_syms: &mut Vec<u16>,
    ) {
        let view = match cand.chunk {
            Some(c) => SpecSlice::OwnedChunk(c),
            None => match self.backing {
                Backing::Slice(s) => SpecSlice::Borrowed(s),
                Backing::Stream(_) => unreachable!(),
            },
        };
        let base_bit = view.base_byte() * 8;
        let local_bit = cand.global_bit.saturating_sub(base_bit);
        let data = view.bytes();
        let level = cand.guessed_level;

        // Cheap 15 ns header sanity pre-filter before touching Huffman tables.
        if !header_plausible(data, local_bit, level) {
            self.stats.prefilter_rejected.fetch_add(1, Ordering::Relaxed);
            self.mark_spec_failed(cand.global_bit);
            return;
        }

        // Stage 1: Huffman entropy acquisition into worker-local `syms`.
        let syms_in = if self.cfg.mode == HelpMode::ScanOnly {
            self.ready
                .mu
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .free_syms
                .pop()
                .unwrap_or_default()
        } else {
            std::mem::take(local_syms)
        };

        let stage1 = catch_unwind(AssertUnwindSafe(|| {
            let mut br = Bits::at(data, local_bit);
            let item = block::read_item_with_scratch(&mut br, level, syms_in, scan_scratch);
            let overran = br.overran();
            let local_end = br.bit_pos();
            (item, overran, local_end)
        }));

        let (item, overran, local_end) = match stage1 {
            Ok(v) => v,
            Err(_) => {
                *scan_scratch = ScanScratch::default();
                self.mark_spec_failed(cand.global_bit);
                return;
            }
        };

        if overran {
            self.stats
                .chunk_overrun_skipped
                .fetch_add(1, Ordering::Relaxed);
            let back = match item {
                Ok(Item::Block(b)) => b.syms,
                Err((_, s)) => s,
                Ok(Item::End(_)) => Vec::new(),
            };
            if self.cfg.mode == HelpMode::TwoStage {
                *local_syms = back;
            } else {
                self.ready.recycle_syms_buf(back);
            }
            self.mark_spec_failed(cand.global_bit);
            return;
        }

        let mut b = match item {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => {
                self.mark_spec_failed(cand.global_bit);
                return;
            }
            Err((_, s)) => {
                if self.cfg.mode == HelpMode::TwoStage {
                    *local_syms = s;
                } else {
                    self.ready.recycle_syms_buf(s);
                }
                self.mark_spec_failed(cand.global_bit);
                return;
            }
        };

        // Self-certification: check next 48 bits at `local_end` are BLOCK_MAGIC or END_MAGIC.
        if !end_bit_certified(data, local_end) {
            self.stats.endcert_rejected.fetch_add(1, Ordering::Relaxed);
            if self.cfg.mode == HelpMode::TwoStage {
                *local_syms = b.syms;
            } else {
                self.ready.recycle_syms_buf(b.syms);
            }
            self.mark_spec_failed(cand.global_bit);
            return;
        }

        let global_end = base_bit + local_end;
        // Release chunk Arc before Stage 2 (no longer needed!).
        drop(view);

        match self.cfg.mode {
            HelpMode::ScanOnly => {
                let syms_bytes = (b.syms.len() * std::mem::size_of::<u16>()) as u64;
                let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
                if cand.global_bit < self.scanner_bit.load(Ordering::Acquire) || sp.stop {
                    sp.entries.remove(&cand.global_bit);
                    sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                    self.spec_inflight_approx
                        .store(sp.spec_inflight, Ordering::Relaxed);
                    drop(sp);
                    self.ready.recycle_syms_buf(b.syms);
                    self.spec_cv.notify_all();
                    return;
                }
                self.stats
                    .syms_handover_bytes
                    .fetch_add(syms_bytes, Ordering::Relaxed);
                sp.entries.insert(
                    cand.global_bit,
                    SpecEntry::ReadySymbols {
                        end_bit: global_end,
                        level,
                        symbols: b,
                    },
                );
                drop(sp);
                self.spec_cv.notify_all();
            }
            HelpMode::TwoStage => {
                let syms_bytes = (b.syms.len() * std::mem::size_of::<u16>()) as u64;
                let crc = b.crc;

                // Publish ONLY the 24-byte `EntropyDone` certificate (InBwt) so the
                // authoritative chain validator can immediately validate & advance!
                {
                    let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
                    if cand.global_bit < self.scanner_bit.load(Ordering::Acquire) || sp.stop {
                        sp.entries.remove(&cand.global_bit);
                        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                        self.spec_inflight_approx
                            .store(sp.spec_inflight, Ordering::Relaxed);
                        drop(sp);
                        *local_syms = b.syms;
                        self.spec_cv.notify_all();
                        return;
                    }
                    sp.entries.insert(
                        cand.global_bit,
                        SpecEntry::InBwt {
                            end_bit: global_end,
                            level,
                            crc,
                            assigned_place: None,
                            discarded: false,
                        },
                    );
                }
                self.spec_cv.notify_all();
                self.stats
                    .syms_local_retained_bytes
                    .fetch_add(syms_bytes, Ordering::Relaxed);

                // Stage 2: Execute MTF + BWT + RLE1 + CRC immediately in-core on L1/L2-warm local `syms`!
                let given = self.ready.take_out_buf();
                #[cfg(traced)]
                let _t_wd = Instant::now();
                let res = catch_unwind(AssertUnwindSafe(|| {
                    let mut returned_syms = Vec::new();
                    let out = decode_owned(&mut b, k, bwt_scratch, |n, s| {
                        returned_syms = s;
                        let mut v = given.unwrap_or_default();
                        v.reserve(n.saturating_sub(v.len()));
                        v
                    });
                    if returned_syms.capacity() == 0 {
                        returned_syms = std::mem::take(&mut b.syms);
                    }
                    (out, returned_syms)
                }));
                #[cfg(traced)]
                crate::thread_stats::add_work_decode(_t_wd.elapsed().as_nanos() as u64);

                let out_res: Result<Vec<u8>, ErrorKind> = match res {
                    Ok((r, s)) => {
                        *local_syms = s;
                        r
                    }
                    Err(_) => {
                        *bwt_scratch = Scratch::default();
                        Err(ErrorKind::Internal("worker panicked".into()))
                    }
                };

                // Reconcile Stage 2 completion with SpecBoard.
                let mut deliver_now: Option<(u64, Res)> = None;
                let mut discard_buf: Option<Vec<u8>> = None;
                {
                    let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
                    match sp.entries.get(&cand.global_bit) {
                        Some(SpecEntry::InBwt {
                            assigned_place: Some(place),
                            ..
                        }) => {
                            let place = *place;
                            sp.entries.remove(&cand.global_bit);
                            sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                            self.spec_inflight_approx
                                .store(sp.spec_inflight, Ordering::Relaxed);
                            let r = out_res.map_err(|kind| Error {
                                kind,
                                block: Some(place),
                                bit: Some(cand.global_bit),
                            });
                            deliver_now = Some((place, r));
                        }
                        Some(SpecEntry::InBwt {
                            discarded: true, ..
                        })
                        | None => {
                            sp.entries.remove(&cand.global_bit);
                            sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                            self.spec_inflight_approx
                                .store(sp.spec_inflight, Ordering::Relaxed);
                            self.stats.false_bwt_wasted.fetch_add(1, Ordering::Relaxed);
                            if let Ok(v) = out_res {
                                discard_buf = Some(v);
                            }
                        }
                        Some(SpecEntry::InBwt {
                            assigned_place: None,
                            discarded: false,
                            ..
                        }) => {
                            if sp.stop {
                                sp.entries.remove(&cand.global_bit);
                                sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                                self.spec_inflight_approx
                                    .store(sp.spec_inflight, Ordering::Relaxed);
                                if let Ok(v) = out_res {
                                    discard_buf = Some(v);
                                }
                            } else {
                                sp.entries.insert(
                                    cand.global_bit,
                                    SpecEntry::BlockReady {
                                        end_bit: global_end,
                                        level,
                                        crc,
                                        res: out_res,
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                }
                self.spec_cv.notify_all();
                if let Some((place, r)) = deliver_now {
                    self.ready.deliver(place, r);
                }
                if let Some(v) = discard_buf {
                    self.ready.recycle_out_buf(v);
                }
            }
        }
    }

    fn mark_spec_failed(&self, global_bit: u64) {
        let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
        sp.entries.insert(global_bit, SpecEntry::Failed);
        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
        self.spec_inflight_approx
            .store(sp.spec_inflight, Ordering::Relaxed);
        drop(sp);
        self.spec_cv.notify_all();
    }

    /// Run one incremental `BLOCK_MAGIC` discovery slice OUTSIDE any lock, claim the first
    /// valid candidate for this worker, and push any remaining candidates for sibling workers.
    fn execute_discovery_and_claim(
        &self,
        chunk: Option<Chunk>,
        base_byte: u64,
        from_local: usize,
        to_local: usize,
        active_level: u32,
        scratch_hits: &mut Vec<u64>,
    ) -> Option<Cand> {
        let view = match chunk {
            Some(c) => SpecSlice::OwnedChunk(c),
            None => match self.backing {
                Backing::Slice(s) => SpecSlice::Borrowed(s),
                Backing::Stream(_) => unreachable!(),
            },
        };
        let data = view.bytes();
        scratch_hits.clear();
        let t0 = Instant::now();
        find_block_magics_fast(data, from_local, to_local, scratch_hits);
        let dt = t0.elapsed().as_nanos() as u64;
        self.stats
            .magic_discover_batches
            .fetch_add(1, Ordering::Relaxed);
        self.stats
            .magic_discover_bytes
            .fetch_add((to_local - from_local) as u64, Ordering::Relaxed);
        self.stats.magic_discover_ns.fetch_add(dt, Ordering::Relaxed);
        if scratch_hits.is_empty() {
            return None;
        }
        self.stats
            .magic_hits
            .fetch_add(scratch_hits.len() as u64, Ordering::Relaxed);

        let chunk_opt = match view {
            SpecSlice::OwnedChunk(c) => Some(c),
            SpecSlice::Borrowed(_) => None,
        };
        let mut lvl = active_level;
        let cur_bit = self.scanner_bit.load(Ordering::Acquire);
        let mut found: Vec<Cand> = Vec::with_capacity(scratch_hits.len());
        let slice_ref = match &chunk_opt {
            Some(c) => &c.data[..],
            None => match self.backing {
                Backing::Slice(s) => s,
                Backing::Stream(_) => unreachable!(),
            },
        };
        for &local_bit in scratch_hits.iter() {
            if let Some(hl) = header_level(slice_ref, local_bit) {
                lvl = hl;
            }
            let global_bit = base_byte * 8 + local_bit;
            if global_bit <= cur_bit {
                continue;
            }
            found.push(Cand {
                global_bit,
                guessed_level: lvl,
                chunk: chunk_opt.clone(),
            });
        }
        if found.is_empty() {
            return None;
        }

        let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
        if sp.stop {
            return None;
        }
        let mut claimed: Option<Cand> = None;
        let mut pushed_extra = false;
        let cur_bit = self.scanner_bit.load(Ordering::Acquire);
        for cand in found {
            if cand.global_bit <= cur_bit || sp.entries.contains_key(&cand.global_bit) {
                continue;
            }
            if claimed.is_none()
                && self
                    .ready
                    .can_speculate(sp.spec_inflight, self.cfg.max_spec_entries)
            {
                sp.entries.insert(cand.global_bit, SpecEntry::InEntropy);
                sp.spec_inflight += 1;
                self.spec_inflight_approx
                    .store(sp.spec_inflight, Ordering::Relaxed);
                claimed = Some(cand);
            } else {
                sp.cands.push_back(cand);
                pushed_extra = true;
            }
        }
        drop(sp);
        if pushed_extra {
            self.jobs.wake_spec_workers();
        }
        claimed
    }

    fn worker_loop(&self, k: Kernels) {
        #[cfg(traced)]
        let _tguard = crate::thread_stats::Guard::new("worker");
        let mut bwt_scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan_scratch = ScanScratch::default();
        let mut local_syms: Vec<u16> = Vec::new();
        let mut hit_buf: Vec<u64> = Vec::with_capacity(64);

        loop {
            // Priority 1: Take authoritative job from scanner queue.
            let (job, qlen, closed, epoch) = self.jobs.try_pop();
            if let Some(mut job) = job {
                self.decode_authoritative_job(&mut job, k, &mut bwt_scratch);
                continue;
            }
            if closed {
                return;
            }

            // Priority 2: Starvation-triggered (or low-water) opportunistic speculative helping!
            if qlen <= self.cfg.trigger_jobs_le {
                match self.try_get_spec_task() {
                    SpecTask::Claimed(cand) => {
                        self.execute_spec_candidate(
                            cand,
                            k,
                            &mut scan_scratch,
                            &mut bwt_scratch,
                            &mut local_syms,
                        );
                        continue;
                    }
                    SpecTask::Discover {
                        chunk,
                        base_byte,
                        from_local,
                        to_local,
                        active_level,
                    } => {
                        if let Some(cand) = self.execute_discovery_and_claim(
                            chunk,
                            base_byte,
                            from_local,
                            to_local,
                            active_level,
                            &mut hit_buf,
                        ) {
                            self.execute_spec_candidate(
                                cand,
                                k,
                                &mut scan_scratch,
                                &mut bwt_scratch,
                                &mut local_syms,
                            );
                        }
                        continue;
                    }
                    SpecTask::None => {}
                }
            }

            // Priority 3: Nothing queued and cannot speculate right now -> sleep cleanly.
            let t_w = Instant::now();
            let (maybe_job, is_closed) = self.jobs.wait_for_change(epoch);
            let wait_ns = t_w.elapsed().as_nanos() as u64;
            self.stats.empty_wait_ns.fetch_add(wait_ns, Ordering::Relaxed);
            self.stats.empty_wait_events.fetch_add(1, Ordering::Relaxed);
            #[cfg(traced)]
            crate::thread_stats::add_work_wait(wait_ns);

            if let Some(mut job) = maybe_job {
                self.decode_authoritative_job(&mut job, k, &mut bwt_scratch);
                continue;
            }
            if is_closed {
                return;
            }
        }
    }

    fn decode_authoritative_job(
        &self,
        job: &mut Job,
        k: Kernels,
        bwt_scratch: &mut Scratch<bwt::OpenCells>,
    ) {
        let given = self.ready.take_out_buf();
        #[cfg(traced)]
        let _t_wd = Instant::now();
        let res = catch_unwind(AssertUnwindSafe(|| {
            let mut returned_syms = Vec::new();
            let out = decode_owned(&mut job.symbols, k, bwt_scratch, |n, s| {
                returned_syms = s;
                let mut v = given.unwrap_or_default();
                v.reserve(n.saturating_sub(v.len()));
                v
            });
            if returned_syms.capacity() == 0 {
                returned_syms = std::mem::take(&mut job.symbols.syms);
            }
            (out, returned_syms)
        }));
        #[cfg(traced)]
        crate::thread_stats::add_work_decode(_t_wd.elapsed().as_nanos() as u64);

        let r: Res = match res {
            Ok((out, s)) => {
                self.ready.recycle_syms_buf(s);
                out.map_err(|kind| Error {
                    kind,
                    block: Some(job.place),
                    bit: Some(job.bit),
                })
            }
            Err(_) => {
                *bwt_scratch = Scratch::default();
                Err(Error {
                    kind: ErrorKind::Internal("worker panicked".into()),
                    block: Some(job.place),
                    bit: Some(job.bit),
                })
            }
        };
        self.ready.deliver(job.place, r);
    }

    /// Authoritative chain validator & fallback serial scanner thread.
    /// Guarantees 100% exact stream chain validation, exact combined CRC, exact block ordering,
    /// and exact per-block malformed-input errors with ZERO whole-file fallback.
    fn chain_scanner_loop(&self) {
        #[cfg(traced)]
        let _tguard = crate::thread_stats::Guard::new("scanner");

        let mut chunk_src = match &self.backing {
            Backing::Stream(inp) => Some(ChunkSource::new(inp.clone())),
            Backing::Slice(_) => None,
        };
        let mut scan_scratch = ScanScratch::default();
        let mut bit = 0u64;
        let mut blocks = 0u64;
        let mut first_stream = true;
        let mut in_stream: Option<(u32, u32)> = None; // (level, combined_crc)
        let mut lookahead = LOOKAHEAD;

        let mut finish_with_err = |place: u64, err: Error| {
            self.ready.finish_err(place, err);
            self.jobs.close();
            let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
            sp.stop = true;
            self.spec_cv.notify_all();
        };

        loop {
            match in_stream {
                None => {
                    let at = bit;
                    let make_err = |kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    };
                    let (hdr, eof) = match &self.backing {
                        Backing::Slice(s) => {
                            let off = (at / 8) as usize;
                            let slice = s.get(off..).unwrap_or(&[]);
                            (slice.get(..4.min(slice.len())).unwrap_or(&[]).to_vec(), true)
                        }
                        Backing::Stream(_) => {
                            match chunk_src.as_mut().unwrap().view(at / 8, 4) {
                                Ok((sl, eof)) => {
                                    (sl.get(..4.min(sl.len())).unwrap_or(&[]).to_vec(), eof)
                                }
                                Err(kind) => {
                                    finish_with_err(blocks, make_err(kind));
                                    return;
                                }
                            }
                        }
                    };
                    if hdr.is_empty() && eof {
                        if first_stream {
                            finish_with_err(blocks, make_err(ErrorKind::Empty));
                            return;
                        }
                        self.stats.blocks_total.store(blocks, Ordering::Relaxed);
                        self.ready.finish_eof(blocks);
                        self.jobs.close();
                        let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
                        sp.stop = true;
                        self.spec_cv.notify_all();
                        return;
                    }
                    match hdr.as_slice() {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => {
                            let level = (l - b'0') as u32;
                            in_stream = Some((level, 0));
                            first_stream = false;
                            bit += 32;
                            self.active_level.store(level, Ordering::Release);
                            self.scanner_bit.store(bit, Ordering::Release);
                        }
                        _ => {
                            let kind = if first_stream {
                                ErrorKind::NotBz2
                            } else {
                                ErrorKind::TrailingData
                            };
                            finish_with_err(blocks, make_err(kind));
                            return;
                        }
                    }
                }
                Some((level, combined)) => {
                    let at = bit;
                    self.scanner_bit.store(at, Ordering::Release);
                    self.evict_before(at);

                    // Wait for an ordered output slot / READY_BYTES cap before issuing.
                    #[cfg(traced)]
                    let _t_sw = Instant::now();
                    let Some((place, mut syms)) = self.ready.wait_for_issue_slot() else {
                        self.jobs.close();
                        return;
                    };
                    #[cfg(traced)]
                    crate::thread_stats::add_scan_wait(_t_sw.elapsed().as_nanos() as u64);
                    debug_assert_eq!(place, blocks);

                    // Check if a speculative worker already claimed or finished `at`!
                    #[cfg(traced)]
                    let _t_sn = Instant::now();
                    let spec_hit = self.try_consume_spec_at(at, level, place);

                    match spec_hit {
                        SpecConsume::H1Symbols { end_bit, symbols } => {
                            #[cfg(traced)]
                            crate::thread_stats::add_scan_work(_t_sn.elapsed().as_nanos() as u64);
                            self.ready.recycle_syms_buf(syms);
                            self.stats.blocks_spec_helped.fetch_add(1, Ordering::Relaxed);
                            let next_comb = combined.rotate_left(1) ^ symbols.crc;
                            bit = end_bit;
                            self.scanner_bit.store(bit, Ordering::Release);
                            if let Some(ref mut cs) = chunk_src {
                                cs.release(bit / 8);
                            }
                            in_stream = Some((level, next_comb));
                            blocks += 1;
                            self.ready.commit_issued(place);
                            self.jobs.push(Job {
                                place,
                                bit: at,
                                symbols,
                            });
                            continue;
                        }
                        SpecConsume::H2Committed {
                            end_bit,
                            crc,
                            ready_res,
                        } => {
                            #[cfg(traced)]
                            crate::thread_stats::add_scan_work(_t_sn.elapsed().as_nanos() as u64);
                            self.ready.recycle_syms_buf(syms);
                            self.stats.blocks_spec_helped.fetch_add(1, Ordering::Relaxed);
                            let next_comb = combined.rotate_left(1) ^ crc;
                            bit = end_bit;
                            self.scanner_bit.store(bit, Ordering::Release);
                            if let Some(ref mut cs) = chunk_src {
                                cs.release(bit / 8);
                            }
                            in_stream = Some((level, next_comb));
                            blocks += 1;
                            self.ready.commit_issued(place);
                            if let Some(res) = ready_res {
                                let r = res.map_err(|kind| Error {
                                    kind,
                                    block: Some(place),
                                    bit: Some(at),
                                });
                                self.ready.deliver(place, r);
                            }
                            self.jobs.wake_spec_workers();
                            continue;
                        }
                        SpecConsume::Miss => {
                            // Standard authoritative serial scan for block/end at `at`.
                            let make_err = |kind| Error {
                                kind,
                                block: Some(place),
                                bit: Some(at),
                            };
                            loop {
                                let base = at / 8;
                                let (data, eof) = match &self.backing {
                                    Backing::Slice(s) => {
                                        (s.get(base as usize..).unwrap_or(&[]), true)
                                    }
                                    Backing::Stream(_) => {
                                        match chunk_src.as_mut().unwrap().view(base, lookahead) {
                                            Ok(v) => v,
                                            Err(kind) => {
                                                self.ready.recycle_syms_buf(syms);
                                                finish_with_err(blocks, make_err(kind));
                                                return;
                                            }
                                        }
                                    }
                                };
                                let local_off = at % 8;
                                let is_end = read48(data, local_off) == Some(END_MAGIC);
                                let given = if is_end {
                                    Vec::new()
                                } else {
                                    std::mem::take(&mut syms)
                                };
                                let mut br = Bits::at(data, local_off);
                                let item = block::read_item_with_scratch(
                                    &mut br,
                                    level,
                                    given,
                                    &mut scan_scratch,
                                );
                                let used = br.bit_pos() - local_off;
                                if br.overran() {
                                    if eof {
                                        match item {
                                            Ok(Item::Block(b)) => self.ready.recycle_syms_buf(b.syms),
                                            Err((_, s)) => self.ready.recycle_syms_buf(s),
                                            Ok(Item::End(_)) => {}
                                        }
                                        self.ready.recycle_syms_buf(syms);
                                        finish_with_err(blocks, make_err(ErrorKind::Truncated));
                                        return;
                                    }
                                    if lookahead >= MAX_ITEM {
                                        self.ready.recycle_syms_buf(syms);
                                        finish_with_err(blocks, make_err(ErrorKind::BlockTooLarge));
                                        return;
                                    }
                                    lookahead =
                                        (lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                                    match item {
                                        Ok(Item::Block(b)) => syms = b.syms,
                                        Ok(Item::End(_)) => {}
                                        Err((_, s)) => syms = s,
                                    }
                                    continue;
                                }
                                #[cfg(traced)]
                                crate::thread_stats::add_scan_work(
                                    _t_sn.elapsed().as_nanos() as u64,
                                );

                                bit += used;
                                self.scanner_bit.store(bit, Ordering::Release);
                                if let Some(ref mut cs) = chunk_src {
                                    cs.release(bit / 8);
                                }
                                match item {
                                    Ok(Item::End(stored)) => {
                                        self.ready.recycle_syms_buf(syms);
                                        if stored != combined {
                                            finish_with_err(
                                                blocks,
                                                make_err(ErrorKind::StreamCrc {
                                                    stored,
                                                    computed: combined,
                                                }),
                                            );
                                            return;
                                        }
                                        bit = bit.div_ceil(8) * 8;
                                        self.scanner_bit.store(bit, Ordering::Release);
                                        in_stream = None;
                                        break;
                                    }
                                    Ok(Item::Block(symbols)) => {
                                        let syms_bytes = (symbols.syms.len()
                                            * std::mem::size_of::<u16>())
                                            as u64;
                                        self.stats
                                            .syms_handover_bytes
                                            .fetch_add(syms_bytes, Ordering::Relaxed);
                                        self.stats
                                            .blocks_serial_scanned
                                            .fetch_add(1, Ordering::Relaxed);
                                        let next_comb = combined.rotate_left(1) ^ symbols.crc;
                                        in_stream = Some((level, next_comb));
                                        blocks += 1;
                                        self.ready.commit_issued(place);
                                        self.jobs.push(Job {
                                            place,
                                            bit: at,
                                            symbols,
                                        });
                                        break;
                                    }
                                    Err((kind, s)) => {
                                        self.ready.recycle_syms_buf(s);
                                        self.ready.recycle_syms_buf(syms);
                                        finish_with_err(blocks, make_err(kind));
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn try_consume_spec_at(&self, at: u64, true_level: u32, place: u64) -> SpecConsume {
        let mut recycle_out: Option<Vec<u8>> = None;
        let mut recycle_syms: Option<Vec<u16>> = None;
        let out = {
            let mut sp = self.spec_mu.lock().unwrap_or_else(|e| e.into_inner());
            // If a worker is currently mid-Stage-1 on this exact bit, wait for its 24B
            // EntropyDone certificate rather than double-scanning!
            if matches!(sp.entries.get(&at), Some(SpecEntry::InEntropy)) {
                self.stats
                    .blocks_spec_waited_entropy
                    .fetch_add(1, Ordering::Relaxed);
                while matches!(sp.entries.get(&at), Some(SpecEntry::InEntropy)) && !sp.stop {
                    sp = self.spec_cv.wait(sp).unwrap_or_else(|e| e.into_inner());
                }
            }
            match sp.entries.get_mut(&at) {
                None => SpecConsume::Miss,
                Some(SpecEntry::Failed) => {
                    sp.entries.remove(&at);
                    SpecConsume::Miss
                }
                Some(SpecEntry::ReadySymbols { level, .. }) => {
                    if *level == true_level {
                        let Some(SpecEntry::ReadySymbols {
                            end_bit, symbols, ..
                        }) = sp.entries.remove(&at)
                        else {
                            unreachable!()
                        };
                        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                        self.spec_inflight_approx
                            .store(sp.spec_inflight, Ordering::Relaxed);
                        SpecConsume::H1Symbols { end_bit, symbols }
                    } else {
                        let Some(SpecEntry::ReadySymbols { symbols, .. }) = sp.entries.remove(&at)
                        else {
                            unreachable!()
                        };
                        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                        self.spec_inflight_approx
                            .store(sp.spec_inflight, Ordering::Relaxed);
                        self.stats
                            .level_mismatch_evicted
                            .fetch_add(1, Ordering::Relaxed);
                        recycle_syms = Some(symbols.syms);
                        SpecConsume::Miss
                    }
                }
                Some(SpecEntry::InBwt {
                    end_bit,
                    level,
                    crc,
                    assigned_place,
                    discarded,
                }) => {
                    if *level == true_level && !*discarded {
                        *assigned_place = Some(place);
                        let eb = *end_bit;
                        let c = *crc;
                        self.stats
                            .blocks_spec_twostage_hit_inbwt
                            .fetch_add(1, Ordering::Relaxed);
                        SpecConsume::H2Committed {
                            end_bit: eb,
                            crc: c,
                            ready_res: None,
                        }
                    } else {
                        *discarded = true;
                        self.stats
                            .level_mismatch_evicted
                            .fetch_add(1, Ordering::Relaxed);
                        SpecConsume::Miss
                    }
                }
                Some(SpecEntry::BlockReady { level, .. }) => {
                    if *level == true_level {
                        let Some(SpecEntry::BlockReady {
                            end_bit, crc, res, ..
                        }) = sp.entries.remove(&at)
                        else {
                            unreachable!()
                        };
                        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                        self.spec_inflight_approx
                            .store(sp.spec_inflight, Ordering::Relaxed);
                        self.stats
                            .blocks_spec_twostage_hit_ready
                            .fetch_add(1, Ordering::Relaxed);
                        SpecConsume::H2Committed {
                            end_bit,
                            crc,
                            ready_res: Some(res),
                        }
                    } else {
                        let Some(SpecEntry::BlockReady { res, .. }) = sp.entries.remove(&at) else {
                            unreachable!()
                        };
                        sp.spec_inflight = sp.spec_inflight.saturating_sub(1);
                        self.spec_inflight_approx
                            .store(sp.spec_inflight, Ordering::Relaxed);
                        self.stats
                            .level_mismatch_evicted
                            .fetch_add(1, Ordering::Relaxed);
                        if let Ok(v) = res {
                            recycle_out = Some(v);
                        }
                        SpecConsume::Miss
                    }
                }
                Some(SpecEntry::InEntropy) => SpecConsume::Miss,
            }
        };
        if let Some(v) = recycle_out {
            self.ready.recycle_out_buf(v);
        }
        if let Some(s) = recycle_syms {
            self.ready.recycle_syms_buf(s);
        }
        out
    }
}

enum SpecConsume {
    Miss,
    H1Symbols {
        end_bit: u64,
        symbols: Symbols,
    },
    H2Committed {
        end_bit: u64,
        crc: u32,
        ready_res: Option<Result<Vec<u8>, ErrorKind>>,
    },
}

struct HaltGuard<'s, 'a>(&'s Shared<'a>);
impl Drop for HaltGuard<'_, '_> {
    fn drop(&mut self) {
        self.0.halt();
    }
}

/// Decode a compressed slice `&[u8]` using `IdleHelp` (`H1` or `H2`), invoking `sink` on
/// each block's decoded bytes in exact stream order.
pub fn decode_slice_into(
    data: &[u8],
    cfg: HelpConfig,
    k: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<HelpStats, Error> {
    let shared = Shared::new(cfg, Backing::Slice(data));
    let shared_ref = &shared;
    std::thread::scope(|s| {
        let _guard = HaltGuard(shared_ref);
        std::thread::Builder::new()
            .name("idlehelp-scan".into())
            .spawn_scoped(s, move || shared_ref.chain_scanner_loop())
            .expect("spawn chain scanner");
        for i in 0..cfg.workers.max(1) {
            std::thread::Builder::new()
                .name(format!("idlehelp-w{i}"))
                .spawn_scoped(s, move || shared_ref.worker_loop(k))
                .expect("spawn worker");
        }
        let mut prev: Option<Vec<u8>> = None;
        loop {
            match shared_ref.ready.take_next(prev.take())? {
                Some(v) => {
                    sink(&v);
                    prev = Some(v);
                    // Reader freed a slot / READY_BYTES -> wake idle workers that paused on cap!
                    shared_ref.jobs.wake_spec_workers();
                }
                None => break,
            }
        }
        Ok(shared_ref.stats.snapshot())
    })
}

fn read_full<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        match r.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(got)
}

/// Decode a streaming `impl Read` input using `IdleHelp` (`H1` or `H2`), invoking `sink` on
/// each block's decoded bytes in exact stream order. Bounded `4 MiB` chunk ring (`INPUT_QUEUE = 2`),
/// zero whole-file buffering, zero whole-file fallback.
pub fn decode_reader_into<R: Read + Send>(
    mut r: R,
    cfg: HelpConfig,
    k: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<HelpStats, Error> {
    let input = Arc::new(SharedInput::new());
    let shared = Shared::new(cfg, Backing::Stream(input.clone()));
    let shared_ref = &shared;
    let chunk_size = cfg.read_chunk_bytes.max(64 << 10);

    std::thread::scope(|s| {
        let _guard = HaltGuard(shared_ref);
        let inp_feed = input.clone();
        std::thread::Builder::new()
            .name("idlehelp-feed".into())
            .spawn_scoped(s, move || {
                #[cfg(traced)]
                let _tguard = crate::thread_stats::Guard::new("feeder");
                loop {
                    let mut buf = inp_feed.take_spare(chunk_size);
                    match read_full(&mut r, &mut buf) {
                        Ok(0) => {
                            inp_feed.finish_eof();
                            shared_ref.jobs.wake_spec_workers();
                            break;
                        }
                        Ok(n) => {
                            buf.truncate(n);
                            if !inp_feed.push_chunk(buf) {
                                break;
                            }
                            shared_ref.jobs.wake_spec_workers();
                        }
                        Err(e) => {
                            inp_feed.fail_read(e);
                            shared_ref.jobs.wake_spec_workers();
                            break;
                        }
                    }
                }
            })
            .expect("spawn feeder");

        std::thread::Builder::new()
            .name("idlehelp-scan".into())
            .spawn_scoped(s, move || shared_ref.chain_scanner_loop())
            .expect("spawn chain scanner");

        for i in 0..cfg.workers.max(1) {
            std::thread::Builder::new()
                .name(format!("idlehelp-w{i}"))
                .spawn_scoped(s, move || shared_ref.worker_loop(k))
                .expect("spawn worker");
        }

        let mut prev: Option<Vec<u8>> = None;
        loop {
            match shared_ref.ready.take_next(prev.take())? {
                Some(v) => {
                    sink(&v);
                    prev = Some(v);
                    shared_ref.jobs.wake_spec_workers();
                }
                None => break,
            }
        }
        Ok(shared_ref.stats.snapshot())
    })
}
