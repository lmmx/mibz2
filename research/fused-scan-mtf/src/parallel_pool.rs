#![deny(unsafe_op_in_unsafe_fn)]
//! Variant V3: AVX2 bit-unaligned 48-bit magic finder + parallel fused `Scan -> MTF -> Invert -> RLE1+CRC`
//! worker pool with exact bit-end chain verification and false-magic rejection.
//!
//! Also includes a matched `Segmented`-backend serial-scan control (`decode_serial_scan_parallel_seg`)
//! so parallel-scan + fused-MTF gains can be cleanly separated from `OpenCells` vs `Segmented`.

use crate::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use crate::fused_mtf::{BlockRoute, RouteMode, V1RunsSink};
use crate::magic::{find_magics, MagicHit, MagicKind};
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::crc;
use mibz2::rle;
use mibz2::{ErrorKind, Kernels};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn repeat_cycle_front(out: &mut [u8], m: usize) {
    let n = out.len();
    if m == 0 || m >= n {
        return;
    }
    // Cycle bytes sit in `out[n - m .. n]` in forward order; move to `out[0..m]` and repeat forward.
    out.copy_within(n - m..n, 0);
    let mut filled = m;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

/// 32-lane MLP, 128-segment anti-straggler backward LF walk over `lf[i] = L[i] | (LF(i) << 8)`,
/// matching `mibz2::bwt::room_segments`'s multi-segment MLP design with zero per-block allocation.
fn walk_lf_back_segmented(
    lf: &mut [u32],
    orig_ptr: u32,
    bufs: &mut Vec<Vec<u8>>,
    out: &mut Vec<u8>,
) {
    let n = lf.len();
    out.clear();
    if n == 0 {
        return;
    }
    const L: usize = 32;
    const S: usize = 128;
    if n < 65536 {
        out.resize(n, 0);
        let mut p = orig_ptr as usize;
        let mut m = n;
        for k in 0..n {
            let e = lf[p];
            out[n - 1 - k] = (e & 0xff) as u8;
            p = (e >> 8) as usize;
            if p == orig_ptr as usize {
                m = k + 1;
                break;
            }
        }
        repeat_cycle_front(out, m);
        return;
    }

    if bufs.len() < S {
        bufs.resize_with(S, Vec::new);
    }

    const MARK: u32 = 1u32 << 31;
    let mut starts = [0usize; S];
    starts[0] = orig_ptr as usize;
    let step = n / S;
    // Hash-free O(1) lookup: store segment index in a tiny open-addressed table or sort/scan.
    // Even simpler: use a 512-entry power-of-2 open-addressed map `(row -> seg_id)`!
    let mut map_row = [u32::MAX; 512];
    let mut map_id = [0u16; 512];
    let mut insert_start = |row: usize, id: usize| {
        let mut h = ((row.wrapping_mul(0x9e37_79b9)) >> 23) & 511;
        while map_row[h] != u32::MAX {
            h = (h + 1) & 511;
        }
        map_row[h] = row as u32;
        map_id[h] = id as u16;
    };

    lf[starts[0]] |= MARK;
    insert_start(starts[0], 0);
    for (k, start_slot) in starts.iter_mut().enumerate().take(S).skip(1) {
        let mut s = (k * step) % n;
        while (lf[s] & MARK) != 0 {
            s = (s + 1) % n;
        }
        lf[s] |= MARK;
        *start_slot = s;
        insert_start(s, k);
    }

    let lookup_id = |row: usize| -> usize {
        let r32 = row as u32;
        let mut h = ((row.wrapping_mul(0x9e37_79b9)) >> 23) & 511;
        loop {
            if map_row[h] == r32 {
                return map_id[h] as usize;
            }
            h = (h + 1) & 511;
        }
    };

    let mut end_seg = [0usize; S];
    let mut lane_seg = [0usize; L];
    let mut lane_cur = [0usize; L];
    let mut next_seg = L;
    let mut n_live = L;

    let init_cap = n / S + 2048;
    for buf in bufs.iter_mut().take(S) {
        buf.clear();
        let cap = buf.capacity();
        if cap < init_cap {
            buf.reserve(init_cap - cap);
        }
    }
    for lane in 0..L {
        lane_seg[lane] = lane;
        let s = starts[lane];
        let e = lf[s] & !MARK;
        bufs[lane].push((e & 0xff) as u8);
        lane_cur[lane] = (e >> 8) as usize;
    }

    let lf_ptr = lf.as_ptr();
    while n_live > 0 {
        for lane in 0..n_live {
            bufs[lane_seg[lane]].reserve(64);
        }
        let mut step_rem = 64usize;
        while step_rem > 0 && n_live > 0 {
            let mut lane = 0usize;
            while lane < n_live {
                let p = lane_cur[lane];
                // SAFETY: `p < n` is an invariant of the BWT LF permutation.
                let e = unsafe { *lf_ptr.add(p) };
                if (e & MARK) != 0 {
                    let seg = lane_seg[lane];
                    end_seg[seg] = lookup_id(p);
                    if next_seg < S {
                        let ns = next_seg;
                        next_seg += 1;
                        lane_seg[lane] = ns;
                        bufs[ns].reserve(step_rem + 2);
                        let se = unsafe { *lf_ptr.add(starts[ns]) } & !MARK;
                        bufs[ns].push((se & 0xff) as u8);
                        lane_cur[lane] = (se >> 8) as usize;
                        lane += 1;
                    } else {
                        n_live -= 1;
                        lane_seg[lane] = lane_seg[n_live];
                        lane_cur[lane] = lane_cur[n_live];
                    }
                    continue;
                }
                let seg = lane_seg[lane];
                // SAFETY: `bufs[seg].reserve(64)` ran before this `<= 64`-step batch.
                unsafe {
                    let b = bufs.get_unchecked_mut(seg);
                    let len = b.len();
                    *b.as_mut_ptr().add(len) = (e & 0xff) as u8;
                    b.set_len(len + 1);
                }
                let next_p = (e >> 8) as usize;
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    std::arch::x86_64::_mm_prefetch(
                        lf_ptr.add(next_p) as *const i8,
                        std::arch::x86_64::_MM_HINT_T0,
                    );
                }
                lane_cur[lane] = next_p;
                lane += 1;
            }
            step_rem -= 1;
        }
    }

    for &s in &starts {
        lf[s] &= !MARK;
    }

    let mut order = [0usize; S];
    let mut ord_len = 0usize;
    let mut k = 0usize;
    for _ in 0..S {
        order[ord_len] = k;
        ord_len += 1;
        k = end_seg[k];
        if k == 0 {
            break;
        }
    }
    let cyc_len: usize = order[..ord_len].iter().map(|&l| bufs[l].len()).sum();
    out.resize(n, 0);
    let mut dst_pos = 0usize;
    for &seg_id in order[..ord_len].iter().rev() {
        let seg = &mut bufs[seg_id];
        seg.reverse();
        let slen = seg.len();
        out[dst_pos..dst_pos + slen].copy_from_slice(seg);
        dst_pos += slen;
    }
    if cyc_len < n {
        let mut filled = cyc_len;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}

/// Build the backward LF table `tt[i] = L[i] | (LF(i) << 8)` directly from `V1RunsSink`'s
/// `runs: &[u16]` (`byte << 8 | len`) and `counts: &[u32; 256]`, matching `src/runs.rs::fill`.
/// Uses safe Rust (`#![deny(unsafe_op_in_unsafe_fn)]`) with AVX2 8-lane stores on x86_64.
pub fn fill_lf_from_runs(runs: &[u16], counts: &[u32; 256], n: usize, tt: &mut Vec<u32>) {
    tt.clear();
    if n == 0 {
        return;
    }
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        base[b] = acc;
        acc += counts[b];
    }
    debug_assert_eq!(acc as usize, n);
    tt.reserve(n + 8);
    // SAFETY: `fill_lf_avx2` writes every index `0..n` exactly once (sum of `runs` lengths == `n`)
    // and `tt` has capacity >= `n + 8` for 8-element SIMD over-writes.
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        unsafe {
            fill_lf_avx2(runs, &mut base, tt.as_mut_ptr());
            tt.set_len(n);
        }
        return;
    }
    tt.resize(n, 0);
    let mut pos = 0usize;
    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let f0 = base[c];
        base[c] = f0 + len as u32;
        let c32 = c as u32;
        for (f, slot) in (f0..).zip(tt[pos..pos + len].iter_mut()) {
            *slot = c32 | (f << 8);
        }
        pos += len;
    }
}

/// # Safety
/// Caller guarantees AVX2, `out` points to at least `n + 8` writable `u32` slots where `n` is
/// the exact sum of `(rec & 0xff)` over `runs`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fill_lf_avx2(runs: &[u16], base: &mut [u32; 256], mut out: *mut u32) {
    use std::arch::x86_64::*;
    let step = _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792);
    let inc8 = _mm256_set1_epi32(2048);
    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let f = base[c];
        base[c] = f + len as u32;
        let first = (c as u32) | (f << 8);
        let mut v = _mm256_add_epi32(_mm256_set1_epi32(first as i32), step);
        unsafe {
            _mm256_storeu_si256(out as *mut __m256i, v);
            if len > 8 {
                let mut i = 8usize;
                while i < len {
                    v = _mm256_add_epi32(v, inc8);
                    _mm256_storeu_si256(out.add(i) as *mut __m256i, v);
                    i += 8;
                }
            }
            out = out.add(len);
        }
    }
}

/// Per-worker reusable scratch for `V3` (zero `Vec<u16>`!).
pub struct WorkerScratch {
    pub scan: FusedScanScratch,
    pub sink: V1RunsSink,
    pub lf_buf: Vec<u32>,
    pub seg_bufs: Vec<Vec<u8>>,
    pub seg_bwt: Segmented,
    pub rle_buf: Vec<u8>,
}

impl Default for WorkerScratch {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            sink: V1RunsSink::new(RouteMode::Adaptive),
            lf_buf: Vec::new(),
            seg_bufs: Vec::new(),
            seg_bwt: Segmented::default(),
            rle_buf: Vec::new(),
        }
    }
}

/// Decoded single block output from a `V3` worker.
pub struct DecodedBlock {
    pub start_bit: u64,
    pub end_bit: u64,
    pub crc: u32,
    pub bytes: Vec<u8>,
}

/// Decode one bzip2 block at `(start_bit, level)` with fused `Scan -> MTF -> Invert -> RLE1+CRC`.
pub fn decode_one_block_fused(
    data: &[u8],
    start_bit: u64,
    level: u32,
    ws: &mut WorkerScratch,
    kernels: Kernels,
) -> Result<DecodedBlock, ErrorKind> {
    let meta = match read_item_fused(data, start_bit, level, &mut ws.scan, &mut ws.sink)? {
        FusedItem::Block(m) => m,
        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
    };
    let n = ws.sink.total_rows;
    if n == 0 {
        let actual_crc = crc::crc32(&[], kernels);
        if actual_crc != meta.crc {
            return Err(ErrorKind::BlockCrc {
                stored: meta.crc,
                computed: actual_crc,
            });
        }
        return Ok(DecodedBlock {
            start_bit,
            end_bit: meta.end_bit,
            crc: meta.crc,
            bytes: Vec::new(),
        });
    }
    if meta.orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }

    let mut out = Vec::with_capacity(n + (n >> 3));
    if ws.sink.route == BlockRoute::Column {
        if ws
            .seg_bwt
            .invert_in_place(&mut ws.sink.ll, &ws.sink.counts, meta.orig_ptr)
        {
            rle::unrle(&ws.sink.ll, &mut out, kernels)?;
        } else {
            ws.rle_buf.clear();
            ws.seg_bwt
                .invert(&ws.sink.ll, &ws.sink.counts, meta.orig_ptr, &mut ws.rle_buf);
            rle::unrle(&ws.rle_buf, &mut out, kernels)?;
        }
    } else {
        // Runs route: build LF table directly from `V1RunsSink::runs` -> 32-lane backward walk
        fill_lf_from_runs(&ws.sink.runs, &ws.sink.counts, n, &mut ws.lf_buf);
        walk_lf_back_segmented(&mut ws.lf_buf, meta.orig_ptr, &mut ws.seg_bufs, &mut ws.rle_buf);
        rle::unrle(&ws.rle_buf, &mut out, kernels)?;
    }

    let actual_crc = crc::crc32(&out, kernels);
    if actual_crc != meta.crc {
        return Err(ErrorKind::BlockCrc {
            stored: meta.crc,
            computed: actual_crc,
        });
    }

    Ok(DecodedBlock {
        start_bit,
        end_bit: meta.end_bit,
        crc: meta.crc,
        bytes: out,
    })
}

/// Per-stage timing and diagnostic telemetry for a `V3` decode.
#[derive(Clone, Debug, Default)]
pub struct V3Stats {
    pub finder_ns: u64,
    pub decode_ns: u64,
    pub join_ns: u64,
    pub total_ns: u64,
    pub block_candidates: usize,
    pub end_candidates: usize,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
}

/// Parse a 4-byte `BZh[1-9]` header at `byte_pos`.
fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    if byte_pos + 4 > data.len() {
        return Err(if byte_pos == 0 {
            ErrorKind::NotBz2
        } else {
            ErrorKind::Truncated
        });
    }
    if &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(ErrorKind::NotBz2);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(ErrorKind::NotBz2);
    }
    Ok((b - b'0') as u32)
}

/// Find every valid byte-aligned `BZh[1-9]` stream header offset in `data` (starting at 0, plus
/// any multistream header immediately following a candidate `END_MAGIC + 32-bit CRC + pad`).
fn assign_candidate_levels(data: &[u8], hits: &[MagicHit]) -> Result<Vec<(u64, u32)>, ErrorKind> {
    let level0 = parse_stream_header(data, 0)?;
    // Collect potential stream boundaries: byte 0 (level0), plus any byte immediately after an
    // END_MAGIC + 32-bit CRC + byte-align padding where `BZh[1-9]` appears.
    let mut stream_starts: Vec<(u64, u32)> = vec![(0, level0)];
    for h in hits {
        if h.kind == MagicKind::End {
            let after_crc_bit = h.bit + 48 + 32;
            let next_byte = after_crc_bit.div_ceil(8) as usize;
            if next_byte + 4 <= data.len()
                && &data[next_byte..next_byte + 3] == b"BZh"
                && (b'1'..=b'9').contains(&data[next_byte + 3])
            {
                let lvl = (data[next_byte + 3] - b'0') as u32;
                stream_starts.push(((next_byte as u64) * 8, lvl));
            }
        }
    }
    stream_starts.sort_unstable_by_key(|&(b, _)| b);
    stream_starts.dedup_by_key(|&mut (b, _)| b);

    let mut block_jobs = Vec::new();
    let mut si = 0usize;
    for h in hits {
        if h.kind != MagicKind::Block {
            continue;
        }
        if h.bit < 32 {
            continue;
        }
        while si + 1 < stream_starts.len() && stream_starts[si + 1].0 + 32 <= h.bit {
            si += 1;
        }
        block_jobs.push((h.bit, stream_starts[si].1));
    }
    Ok(block_jobs)
}

/// Variant V3: Paid end-to-end parallel magic-indexed fused decoder.
///
/// 1. Runs AVX2 bit-unaligned 48-bit magic finder across zero-copy `data`.
/// 2. Dispatches candidate block bit-offsets across `threads` workers executing fused
///    `Huffman -> L1d MTF -> Runs/Column -> BWT -> RLE1+CRC`.
/// 3. Walks the exact bit-end chain from bit 32 across all streams, rejecting any false magics
///    whose `start_bit < cur_bit`, verifying every block's exact bit-end and every stream's
///    combined CRC, and failing with exact libbzip2 error semantics on malformed streams.
pub fn decode_v3_parallel(
    data: &[u8],
    threads: usize,
) -> Result<(Vec<u8>, V3Stats), ErrorKind> {
    let t0 = Instant::now();
    let mut stats = V3Stats::default();
    let kernels = Kernels::detect();

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let _ = parse_stream_header(data, 0)?;

    // Phase 1: AVX2 48-bit magic finder (BLOCK_MAGIC + END_MAGIC)
    let tf0 = Instant::now();
    let hits = find_magics(data);
    stats.finder_ns = tf0.elapsed().as_nanos() as u64;

    stats.block_candidates = hits.iter().filter(|h| h.kind == MagicKind::Block).count();
    stats.end_candidates = hits.iter().filter(|h| h.kind == MagicKind::End).count();

    let jobs = assign_candidate_levels(data, &hits)?;

    // Phase 2: Parallel fused decode of all candidate blocks
    let td0 = Instant::now();
    let n_jobs = jobs.len();
    let results: Vec<Result<DecodedBlock, ErrorKind>> = if threads <= 1 || n_jobs <= 1 {
        let mut ws = WorkerScratch::default();
        jobs.iter()
            .map(|&(bit, lvl)| decode_one_block_fused(data, bit, lvl, &mut ws, kernels))
            .collect()
    } else {
        let n_workers = threads.min(n_jobs);
        let next = AtomicUsize::new(0);
        let slots: Vec<std::sync::Mutex<Option<Result<DecodedBlock, ErrorKind>>>> =
            (0..n_jobs).map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|s| {
            for _ in 0..n_workers {
                let next_ref = &next;
                let jobs_ref = &jobs;
                let slots_ref = &slots;
                s.spawn(move || {
                    let mut ws = WorkerScratch::default();
                    loop {
                        let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= jobs_ref.len() {
                            break;
                        }
                        let (bit, lvl) = jobs_ref[idx];
                        let res = decode_one_block_fused(data, bit, lvl, &mut ws, kernels);
                        *slots_ref[idx].lock().unwrap() = Some(res);
                    }
                });
            }
        });
        slots
            .into_iter()
            .map(|m| m.into_inner().unwrap().unwrap())
            .collect()
    };
    stats.decode_ns = td0.elapsed().as_nanos() as u64;

    // Index decoded results by exact `start_bit`
    let tj0 = Instant::now();
    let mut by_bit: HashMap<u64, Result<DecodedBlock, ErrorKind>> =
        HashMap::with_capacity(results.len());
    for (job, res) in jobs.iter().zip(results) {
        by_bit.insert(job.0, res);
    }

    // Phase 3: Exact bit-end chain verification across all concatenated streams
    let mut out = Vec::new();
    let mut byte_pos = 0usize;
    let mut fallback_ws: Option<WorkerScratch> = None;

    loop {
        let level = parse_stream_header(data, byte_pos)?;
        stats.streams += 1;
        let mut cur_bit = (byte_pos as u64) * 8 + 32;
        let mut combined_crc = 0u32;

        loop {
            // Check exact magic at `cur_bit`
            let mut r = crate::fused_huff::Reg::at(data, cur_bit);
            let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
            if r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            if magic == mibz2::block::END_MAGIC {
                let expected_comb = r.bits(data, 32);
                if r.overran(data) {
                    return Err(ErrorKind::Truncated);
                }
                if combined_crc != expected_comb {
                    return Err(ErrorKind::StreamCrc {
                        stored: expected_comb,
                        computed: combined_crc,
                    });
                }
                let end_bit = r.bit_pos();
                byte_pos = end_bit.div_ceil(8) as usize;
                break;
            }
            if magic != mibz2::block::BLOCK_MAGIC {
                return Err(ErrorKind::BadBlockMagic);
            }

            let blk = match by_bit.remove(&cur_bit) {
                Some(Ok(b)) => b,
                Some(Err(err)) => {
                    // Could happen if candidate was decoded with wrong guessed level on a crafted stream;
                    // verify directly with the true `level`.
                    let ws = fallback_ws.get_or_insert_with(WorkerScratch::default);
                    match decode_one_block_fused(data, cur_bit, level, ws, kernels) {
                        Ok(b) => b,
                        Err(_) => return Err(err),
                    }
                }
                None => {
                    let ws = fallback_ws.get_or_insert_with(WorkerScratch::default);
                    decode_one_block_fused(data, cur_bit, level, ws, kernels)?
                }
            };
            combined_crc = combined_crc.rotate_left(1) ^ blk.crc;
            out.extend_from_slice(&blk.bytes);
            cur_bit = blk.end_bit;
            stats.real_blocks += 1;
        }

        if byte_pos >= data.len() {
            break;
        }
        // Check if another stream starts here (matches `mibz2::decode`: trailing bytes that don't
        // start `BZh[1-9]` are `TrailingData`).
        if byte_pos + 4 > data.len()
            || &data[byte_pos..byte_pos + 3] != b"BZh"
            || !(b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            return Err(ErrorKind::TrailingData);
        }
    }

    stats.false_magics_rejected = stats.block_candidates.saturating_sub(stats.real_blocks);
    stats.join_ns = tj0.elapsed().as_nanos() as u64;
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    Ok((out, stats))
}

/// Matched-BWT control: shipped serial `block::read_item_with_scratch` (writing `Vec<u16>`)
/// followed by parallel `Segmented` workers (`runs::front` / `mtf::mtf` -> `Segmented::invert_runs`
/// or `invert_in_place` -> `rle::unrle` -> `crc::crc32`), isolating parallel fused scan+MTF from
/// `OpenCells` vs `Segmented`.
pub fn decode_serial_scan_parallel_seg(
    data: &[u8],
    threads: usize,
) -> Result<Vec<u8>, ErrorKind> {
    let kernels = Kernels::detect();
    let mut scan_scratch = ScanScratch::default();
    let mut blocks = Vec::new();
    let mut byte_pos = 0usize;

    // Serial scan all blocks across streams into Vec<Symbols>
    loop {
        let level = parse_stream_header(data, byte_pos)?;
        let mut br = Bits::at(data, (byte_pos as u64) * 8 + 32);
        let mut stream_blocks = Vec::new();
        let expected_comb;
        loop {
            let item = read_item_with_scratch(&mut br, level, Vec::new(), &mut scan_scratch)
                .map_err(|(e, _)| e)?;
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            match item {
                Item::Block(syms) => stream_blocks.push(syms),
                Item::End(c) => {
                    expected_comb = c;
                    byte_pos = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
            }
        }
        blocks.push((stream_blocks, expected_comb));
        if byte_pos >= data.len() {
            break;
        }
        if byte_pos + 4 > data.len()
            || &data[byte_pos..byte_pos + 3] != b"BZh"
            || !(b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            return Err(ErrorKind::TrailingData);
        }
    }

    // Flatten jobs for parallel worker execution
    let mut flat = Vec::new();
    let mut stream_meta = Vec::new();
    for (sb, comb) in blocks {
        let start = flat.len();
        flat.extend(sb);
        stream_meta.push((start, flat.len(), comb));
    }

    let decode_sym = |b: &mibz2::block::Symbols,
                      runs: &mut mibz2::runs::Runs,
                      seg: &mut Segmented,
                      ll: &mut Vec<u8>,
                      rle_buf: &mut Vec<u8>|
     -> Result<(u32, Vec<u8>), ErrorKind> {
        let mut out = Vec::new();
        if mibz2::runs::takes_runs(b) {
            let n = mibz2::runs::front(b, runs, kernels)?;
            if n > 0 {
                if b.orig_ptr as usize >= n {
                    return Err(ErrorKind::BadOrigPtr);
                }
                rle_buf.clear();
                let ok = seg.invert_runs(runs, n, b.orig_ptr, rle_buf, kernels);
                assert!(ok);
                rle::unrle(rle_buf, &mut out, kernels)?;
            }
        } else {
            let mut counts = [0u32; 256];
            ll.clear();
            mibz2::mtf::mtf(b, ll, &mut counts, kernels)?;
            let n = ll.len();
            if n > 0 {
                if b.orig_ptr as usize >= n {
                    return Err(ErrorKind::BadOrigPtr);
                }
                if seg.invert_in_place(ll, &counts, b.orig_ptr) {
                    rle::unrle(ll, &mut out, kernels)?;
                } else {
                    rle_buf.clear();
                    seg.invert(ll, &counts, b.orig_ptr, rle_buf);
                    rle::unrle(rle_buf, &mut out, kernels)?;
                }
            }
        }
        let actual = crc::crc32(&out, kernels);
        if actual != b.crc {
            return Err(ErrorKind::BlockCrc {
                stored: b.crc,
                computed: actual,
            });
        }
        Ok((b.crc, out))
    };

    let n_jobs = flat.len();
    let decoded: Vec<Result<(u32, Vec<u8>), ErrorKind>> = if threads <= 1 || n_jobs <= 1 {
        let mut runs = mibz2::runs::Runs::default();
        let mut seg = Segmented::default();
        let mut ll = Vec::new();
        let mut rle_buf = Vec::new();
        flat.iter()
            .map(|b| decode_sym(b, &mut runs, &mut seg, &mut ll, &mut rle_buf))
            .collect()
    } else {
        let n_workers = threads.min(n_jobs);
        let next = AtomicUsize::new(0);
        type BlockSlot = std::sync::Mutex<Option<Result<(u32, Vec<u8>), ErrorKind>>>;
        let slots: Vec<BlockSlot> = (0..n_jobs).map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|s| {
            for _ in 0..n_workers {
                let next_ref = &next;
                let flat_ref = &flat;
                let slots_ref = &slots;
                s.spawn(move || {
                    let mut runs = mibz2::runs::Runs::default();
                    let mut seg = Segmented::default();
                    let mut ll = Vec::new();
                    let mut rle_buf = Vec::new();
                    loop {
                        let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= flat_ref.len() {
                            break;
                        }
                        let res = decode_sym(
                            &flat_ref[idx],
                            &mut runs,
                            &mut seg,
                            &mut ll,
                            &mut rle_buf,
                        );
                        *slots_ref[idx].lock().unwrap() = Some(res);
                    }
                });
            }
        });
        slots
            .into_iter()
            .map(|m| m.into_inner().unwrap().unwrap())
            .collect()
    };

    let mut out = Vec::new();
    let mut parts: Vec<Option<(u32, Vec<u8>)>> = Vec::with_capacity(decoded.len());
    for r in decoded {
        parts.push(Some(r?));
    }
    for (start, end, expected_comb) in stream_meta {
        let mut comb = 0u32;
        for slot in &mut parts[start..end] {
            let (bcrc, bytes) = slot.take().unwrap();
            comb = comb.rotate_left(1) ^ bcrc;
            out.extend_from_slice(&bytes);
        }
        if comb != expected_comb {
            return Err(ErrorKind::StreamCrc {
                stored: expected_comb,
                computed: comb,
            });
        }
    }
    Ok(out)
}
