//! Exact run-space move-structure construction, linear-array d-balancing,
//! and move-pointer band squaring (`M_1 -> M_2 -> M_4 -> M_8 -> M_{16}`).
//!
//! All algorithms are `#![forbid(unsafe_code)]`, operate purely in band/run space
//! without materialising any `4n` row array, and preserve exact forward-order
//! little-endian word packing `(word_i << (8*k)) | word_j`.

/// Error returned on malformed block inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveError {
    EmptyBlock,
    OrigPtrOutOfRange { orig_ptr: u32, n: usize },
    RunLengthMismatch { expected: usize, got: usize },
    InvalidRunRecord(u16),
    TooManyBands(usize),
}

/// Statistics collected during construction for structural census and theorem verification.
#[derive(Debug, Clone, Default)]
pub struct BuildStats {
    pub r_runs: usize,
    pub m1_cursor_steps: usize,
    pub bands_before_balance: usize,
    pub bands_after_balance: usize,
    pub balance_passes: usize,
    pub balance_splits: usize,
    pub max_span_after: usize,
    pub square_remap_ff_total: usize,
}

/// Move table emitting `k` bytes per step (`k` in `{1, 2, 4, 8}`).
///
/// Layout is Structure-of-Arrays (SoA) so fast-forward touches only `lens` (4 B/band)
/// and hot stepping accesses `dest` (8 B/band packed `(dest_band, dest_off, flags)`)
/// and `words` (8 B/band or 4 B/band).
#[derive(Debug, Clone, Default)]
pub struct MoveTable64 {
    /// Block length `n`.
    pub n: usize,
    /// Step width `k` in bytes (`1`, `2`, `4`, or `8`).
    pub k: usize,
    /// Number of bands `B`.
    pub num_bands: usize,
    /// Width of each band `b` in `[0, B)`. Always `>= 1`; sum equals `n`.
    pub lens: Vec<u32>,
    /// Packed destination per band `b`:
    /// - bits `0..24`: `dest_band` (up to 16M bands)
    /// - bits `24..48`: `dest_off` (up to 16M offset; `< lens[dest_band]`)
    /// - bit  `63`: `FLAG_SENTINEL` (set on `<= S*k` bands containing a multi-lane sentinel)
    pub dest: Vec<u64>,
    /// Forward-order little-endian `k`-byte word emitted when stepping from band `b`.
    /// Byte 0 (LSB) is `L[LF^{k-1}(x)]`, byte `k-1` is `L[x]`.
    pub words: Vec<u64>,
    /// Prefix sums of `lens` (length `B + 1`, `starts[0] = 0`, `starts[B] = n`).
    /// Computed on demand for sentinel placement or census.
    pub starts: Vec<u32>,
}

pub const FLAG_SENTINEL: u64 = 1u64 << 63;
const MASK_24: u64 = (1u64 << 24) - 1;

#[inline(always)]
pub fn pack_dest(dest_band: u32, dest_off: u32) -> u64 {
    (dest_band as u64) | ((dest_off as u64) << 24)
}

#[inline(always)]
pub fn unpack_dest_band(packed: u64) -> usize {
    (packed & MASK_24) as usize
}

#[inline(always)]
pub fn unpack_dest_off(packed: u64) -> u32 {
    ((packed >> 24) & MASK_24) as u32
}

/// Compact 16-byte AoS band for `k = 8` (1 cache line = 4 bands; 1 load fetches word + dest).
#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct PackedBand8 {
    /// Bits `0..20`: `dest_band` (< 1M)
    /// Bits `20..40`: `dest_off` (< 1M)
    /// Bits `40..60`: `len` (< 1M)
    /// Bit  `63`: `FLAG_SENTINEL`
    pub meta: u64,
    pub word: u64,
}

const MASK_20: u64 = (1u64 << 20) - 1;

#[inline(always)]
pub fn pack_meta20(dest_band: u32, dest_off: u32, len: u32) -> u64 {
    (dest_band as u64) | ((dest_off as u64) << 20) | ((len as u64) << 40)
}

#[inline(always)]
pub fn unpack_meta20(meta: u64) -> (usize, u32, u32) {
    let db = (meta & MASK_20) as usize;
    let doff = ((meta >> 20) & MASK_20) as u32;
    let len = ((meta >> 40) & MASK_20) as u32;
    (db, doff, len)
}

/// Move table emitting `k = 16` bytes per step (`u128` inline word).
#[derive(Debug, Clone, Default)]
pub struct MoveTable128 {
    pub n: usize,
    pub k: usize,
    pub num_bands: usize,
    pub lens: Vec<u32>,
    pub dest: Vec<u64>,
    pub words: Vec<u128>,
    pub starts: Vec<u32>,
}

/// Reusable scratch buffers across blocks to avoid repeated heap allocation.
#[derive(Debug, Default)]
pub struct MoveScratch {
    pub ping: MoveTable64,
    pub pong: MoveTable64,
    pub t128: MoveTable128,
    pub packed8: Vec<PackedBand8>,
    pub split_start: Vec<u32>,
    pub tmp_band: Vec<u32>,
    pub tmp_off: Vec<u32>,
    pub run_bytes: Vec<u8>,
    pub run_lens: Vec<u32>,
    pub run_starts: Vec<u32>,
    pub peak_scratch_bytes: usize,
}

impl MoveScratch {
    pub fn record_peak(&mut self) {
        let cur = self.allocated_bytes();
        if cur > self.peak_scratch_bytes {
            self.peak_scratch_bytes = cur;
        }
    }

    pub fn allocated_bytes(&self) -> usize {
        table64_cap_bytes(&self.ping)
            + table64_cap_bytes(&self.pong)
            + table128_cap_bytes(&self.t128)
            + self.packed8.capacity() * std::mem::size_of::<PackedBand8>()
            + self.split_start.capacity() * 4
            + self.tmp_band.capacity() * 4
            + self.tmp_off.capacity() * 4
            + self.run_bytes.capacity()
            + self.run_lens.capacity() * 4
            + self.run_starts.capacity() * 4
    }
}

pub fn table64_cap_bytes(t: &MoveTable64) -> usize {
    t.lens.capacity() * 4
        + t.dest.capacity() * 8
        + t.words.capacity() * 8
        + t.starts.capacity() * 4
}

pub fn table64_live_bytes(t: &MoveTable64) -> usize {
    // Persistent bytes needed by walk: lens (4B) + dest (8B) + words (k-dependent: 4B for k<=4, 8B for k=8)
    let wb = if t.k <= 4 { 4 } else { 8 };
    t.num_bands * (4 + 8 + wb)
}

pub fn table128_cap_bytes(t: &MoveTable128) -> usize {
    t.lens.capacity() * 4
        + t.dest.capacity() * 8
        + t.words.capacity() * 16
        + t.starts.capacity() * 4
}

pub fn table128_live_bytes(t: &MoveTable128) -> usize {
    t.num_bands * (4 + 8 + 16)
}

/// Build `M_1` directly from `mibz2::runs::Runs::records()` (`byte << 8 | len`) and `n`
/// in strictly `O(r)` time via 256 monotone bucket cursors (Theorem 1).
///
/// Adjacent same-byte capped-127 records are merged into maximal L-runs on the fly.
pub fn build_m1_from_records(
    records: &[u16],
    n: usize,
    out: &mut MoveTable64,
    scratch: &mut MoveScratch,
    stats: Option<&mut BuildStats>,
) -> Result<(), MoveError> {
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if n >= (1 << 24) {
        return Err(MoveError::TooManyBands(n));
    }

    // Pass 1: Merge adjacent same-byte capped-127 records into maximal L-runs
    // and accumulate per-byte counts + prefix starts.
    scratch.run_bytes.clear();
    scratch.run_lens.clear();
    scratch.run_starts.clear();
    let mut counts = [0u32; 256];
    let mut pos = 0u32;

    for &rec in records {
        let len = (rec & 0xFF) as u32;
        if len == 0 {
            return Err(MoveError::InvalidRunRecord(rec));
        }
        let byte = (rec >> 8) as u8;
        counts[byte as usize] += len;
        if let Some(&prev_b) = scratch.run_bytes.last() {
            if prev_b == byte {
                *scratch.run_lens.last_mut().unwrap() += len;
                pos += len;
                continue;
            }
        }
        scratch.run_bytes.push(byte);
        scratch.run_lens.push(len);
        scratch.run_starts.push(pos);
        pos += len;
    }

    if pos as usize != n {
        return Err(MoveError::RunLengthMismatch {
            expected: n,
            got: pos as usize,
        });
    }
    let r = scratch.run_bytes.len();
    scratch.run_starts.push(pos);

    build_m1_from_maximal_runs(
        &scratch.run_bytes,
        &scratch.run_lens,
        &scratch.run_starts,
        &counts,
        n,
        r,
        out,
        stats,
    )
}

/// Build `M_1` directly from a raw last-column slice `ll` (used by exhaustive unit tests
/// and dense fallback verification).
pub fn build_m1_from_l(
    ll: &[u8],
    out: &mut MoveTable64,
    scratch: &mut MoveScratch,
    stats: Option<&mut BuildStats>,
) -> Result<(), MoveError> {
    let n = ll.len();
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    scratch.run_bytes.clear();
    scratch.run_lens.clear();
    scratch.run_starts.clear();
    let mut counts = [0u32; 256];
    let mut i = 0usize;
    while i < n {
        let c = ll[i];
        let start = i;
        i += 1;
        while i < n && ll[i] == c {
            i += 1;
        }
        let len = (i - start) as u32;
        counts[c as usize] += len;
        scratch.run_bytes.push(c);
        scratch.run_lens.push(len);
        scratch.run_starts.push(start as u32);
    }
    let r = scratch.run_bytes.len();
    scratch.run_starts.push(n as u32);

    build_m1_from_maximal_runs(
        &scratch.run_bytes,
        &scratch.run_lens,
        &scratch.run_starts,
        &counts,
        n,
        r,
        out,
        stats,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_m1_from_maximal_runs(
    run_bytes: &[u8],
    run_lens: &[u32],
    run_starts: &[u32],
    counts: &[u32; 256],
    n: usize,
    r: usize,
    out: &mut MoveTable64,
    stats: Option<&mut BuildStats>,
) -> Result<(), MoveError> {
    // Prefix sums C[c] = start of F-bucket c.
    let mut f_cur = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        f_cur[c] = acc;
        acc += counts[c];
    }

    // Initialize 256 monotone run cursors j[c]: the L-run containing C[c].
    // One single linear scan over C[0..256] and run_starts[0..r]: O(r + 256).
    let mut j_cur = [0u32; 256];
    let mut run_idx = 0usize;
    for c in 0..256 {
        if counts[c] == 0 {
            continue;
        }
        let target = f_cur[c];
        while run_idx + 1 < r && run_starts[run_idx + 1] <= target {
            run_idx += 1;
        }
        j_cur[c] = run_idx as u32;
    }

    out.n = n;
    out.k = 1;
    out.num_bands = r;
    out.lens.clear();
    out.lens.extend_from_slice(run_lens);
    out.dest.clear();
    out.dest.reserve(r);
    out.words.clear();
    out.words.reserve(r);
    out.starts.clear();
    out.starts.extend_from_slice(run_starts);

    // Single linear pass: compute (dest_band, dest_off) via monotone j_cur[c].
    // Theorem 1: total while-increments across the entire block <= r.
    let mut cursor_steps = 0usize;
    for i in 0..r {
        let c = run_bytes[i] as usize;
        let len = run_lens[i];
        let q = f_cur[c];
        f_cur[c] = q + len;

        let mut j = j_cur[c] as usize;
        while run_starts[j + 1] <= q {
            j += 1;
            cursor_steps += 1;
        }
        j_cur[c] = j as u32;
        let off = q - run_starts[j];
        out.dest.push(pack_dest(j as u32, off));
        out.words.push(c as u64);
    }

    if let Some(st) = stats {
        st.r_runs = r;
        st.m1_cursor_steps = cursor_steps;
    }
    Ok(())
}

/// Measure maximum fast-forward span across all bands in `t`.
pub fn max_span_64(t: &MoveTable64) -> usize {
    let mut max_s = 0usize;
    let b_cnt = t.num_bands;
    for i in 0..b_cnt {
        let len = t.lens[i];
        let d = t.dest[i];
        let mut b = unpack_dest_band(d);
        let mut rem = unpack_dest_off(d) + len;
        let mut s = 0usize;
        while rem > t.lens[b] {
            rem -= t.lens[b];
            b += 1;
            s += 1;
        }
        if s > max_s {
            max_s = s;
        }
    }
    max_s
}

/// Exact linear-array `d`-balancing (`d >= 2`) for `MoveTable64` (Theorem 2).
///
/// Repeatedly splits every band `i` whose output interval crosses `>= 2*d` target bands
/// into chunks of at most `d` target bands (each split cuts off `d` target bands so piece 1
/// has `span == d - 1`). By potential `Phi = sum_j max(0, span(j) - (d - 1))`,
/// total splits across all passes are strictly `<= (B_0 - 1) / (d - 1)` and at termination
/// every band has `span(i) <= 2*d - 1`.
///
/// Uses only linear array sweeps (no sort, no binary search, no tree).
pub fn balance_d_64(
    src: &mut MoveTable64,
    dst: &mut MoveTable64,
    split_start: &mut Vec<u32>,
    d: usize,
    mut stats: Option<&mut BuildStats>,
) {
    assert!(d >= 2, "d-balancing requires d >= 2");
    let b0 = src.num_bands;
    if let Some(st) = stats.as_deref_mut() {
        st.bands_before_balance = b0;
    }
    if b0 <= 2 * d {
        if let Some(st) = stats.as_deref_mut() {
            st.bands_after_balance = b0;
            st.max_span_after = max_span_64(src);
        }
        return;
    }

    let threshold = 2 * d;
    let mut passes = 0usize;
    let mut total_splits = 0usize;

    loop {
        let b_cnt = src.num_bands;
        dst.n = src.n;
        dst.k = src.k;
        dst.lens.clear();
        dst.dest.clear();
        dst.words.clear();
        dst.starts.clear();
        split_start.clear();
        split_start.reserve(b_cnt + 1);

        let mut pass_splits = 0usize;
        for i in 0..b_cnt {
            split_start.push(dst.lens.len() as u32);
            let len = src.lens[i];
            let word = src.words[i];
            let packed = src.dest[i];
            let db0 = unpack_dest_band(packed);
            let doff0 = unpack_dest_off(packed);

            // Fast check: does band i cross >= 2*d boundaries?
            let mut b = db0;
            let mut rem = doff0 + len;
            let mut span = 0usize;
            while rem > src.lens[b] {
                rem -= src.lens[b];
                b += 1;
                span += 1;
                if span >= threshold {
                    break;
                }
            }

            if span < threshold {
                dst.lens.push(len);
                dst.dest.push(packed);
                dst.words.push(word);
            } else {
                // Split band i into chunks, each spanning `d - 1` strictly-interior boundaries
                // (advancing `d` target bands per cut) until remaining span < threshold.
                let mut cur_b = db0;
                let mut cur_off = doff0;
                let mut cur_rem = len;
                loop {
                    // Check if remaining piece spans >= threshold target boundaries.
                    let mut tb = cur_b;
                    let mut trem = cur_off + cur_rem;
                    let mut tspan = 0usize;
                    while trem > src.lens[tb] {
                        trem -= src.lens[tb];
                        tb += 1;
                        tspan += 1;
                        if tspan >= threshold {
                            break;
                        }
                    }
                    if tspan < threshold {
                        dst.lens.push(cur_rem);
                        dst.dest.push(pack_dest(cur_b as u32, cur_off));
                        dst.words.push(word);
                        break;
                    }
                    // Cut off exactly `d` target bands (piece 1 covers cur_b .. cur_b + d - 1,
                    // ending right at start of cur_b + d; strictly interior boundaries = d - 1).
                    let mut piece_len = src.lens[cur_b] - cur_off;
                    for step in 1..d {
                        piece_len += src.lens[cur_b + step];
                    }
                    dst.lens.push(piece_len);
                    dst.dest.push(pack_dest(cur_b as u32, cur_off));
                    dst.words.push(word);

                    cur_b += d;
                    cur_off = 0;
                    cur_rem -= piece_len;
                    pass_splits += 1;
                }
            }
        }
        split_start.push(dst.lens.len() as u32);
        dst.num_bands = dst.lens.len();

        if pass_splits == 0 {
            break;
        }
        passes += 1;
        total_splits += pass_splits;

        // Compute dst.starts so huge split runs remap in O(log split_cnt) instead of O(split_cnt).
        fill_starts_64(dst);

        // Remap every dst band's (old_band, old_off) into new sub-band index via split_start.
        let new_b = dst.num_bands;
        for u in 0..new_b {
            let p = dst.dest[u];
            let old_b = unpack_dest_band(p);
            let mut off = unpack_dest_off(p);
            let lo = split_start[old_b] as usize;
            let hi = split_start[old_b + 1] as usize;
            let nb = if hi - lo <= 8 {
                let mut cur = lo;
                while off >= dst.lens[cur] {
                    off -= dst.lens[cur];
                    cur += 1;
                }
                cur
            } else {
                let target = dst.starts[lo] + off;
                let rel = dst.starts[lo..hi].partition_point(|&s| s <= target) - 1;
                let cur = lo + rel;
                off = target - dst.starts[cur];
                cur
            };
            dst.dest[u] = pack_dest(nb as u32, off);
        }

        std::mem::swap(src, dst);
    }

    if let Some(st) = stats {
        st.bands_after_balance = src.num_bands;
        st.balance_passes = passes;
        st.balance_splits = total_splits;
        st.max_span_after = max_span_64(src);
    }
}

/// Exact move-pointer band squaring `M_k -> M_{2k}` for `k` in `{1, 2, 4}` (Theorem 3).
///
/// Packs words in forward output little-endian order: `(word_i << (8 * k)) | word_j`.
/// Produces exact `dst` with `dst.num_bands <= 2 * src.num_bands - 1` and `dst.k == 2 * src.k`.
pub fn square_64(
    src: &mut MoveTable64,
    dst: &mut MoveTable64,
    split_start: &mut Vec<u32>,
    tmp_band: &mut Vec<u32>,
    tmp_off: &mut Vec<u32>,
    stats: Option<&mut BuildStats>,
) -> Result<(), MoveError> {
    let k = src.k;
    assert!(k == 1 || k == 2 || k == 4, "square_64 supports k in 1,2,4");
    let shift = 8 * k;
    let b_cnt = src.num_bands;
    if src.starts.len() != b_cnt + 1 {
        fill_starts_64(src);
    }

    dst.n = src.n;
    dst.k = 2 * k;
    dst.lens.clear();
    dst.dest.clear();
    dst.words.clear();
    dst.starts.clear();
    split_start.clear();
    split_start.reserve(b_cnt + 1);
    tmp_band.clear();
    tmp_off.clear();

    let est = b_cnt.saturating_mul(3) / 2 + 16;
    dst.lens.reserve(est);
    dst.dest.reserve(est);
    dst.words.reserve(est);
    tmp_band.reserve(est);
    tmp_off.reserve(est);

    // Phase A: Linear band merge. Exact iterations == dst.num_bands <= 2*B - 1.
    for i in 0..b_cnt {
        split_start.push(dst.lens.len() as u32);
        let wi_shifted = src.words[i] << shift;
        let mut rem = src.lens[i];
        let di = src.dest[i];
        let mut j = unpack_dest_band(di);
        let mut off = unpack_dest_off(di);

        while rem > 0 {
            let avail = src.lens[j] - off;
            let take = rem.min(avail);

            dst.lens.push(take);
            dst.words.push(wi_shifted | src.words[j]);

            let dj = src.dest[j];
            let tb = unpack_dest_band(dj);
            let toff = unpack_dest_off(dj) + off;
            tmp_band.push(tb as u32);
            tmp_off.push(toff);

            rem -= take;
            off = 0;
            j += 1;
        }
    }
    split_start.push(dst.lens.len() as u32);
    let out_b = dst.lens.len();
    if out_b >= (1 << 24) {
        return Err(MoveError::TooManyBands(out_b));
    }
    dst.num_bands = out_b;
    fill_starts_64(dst);

    // Phase B: Fast-forward (tb, toff) in `src` (with O(log B) fallback after 4 steps so
    // unbalanced long bands never cause O(span^2) blowup), then remap via `split_start`.
    let mut ff_total = 0usize;
    for u in 0..out_b {
        let mut b = tmp_band[u] as usize;
        let mut off = tmp_off[u];
        if off >= src.lens[b] {
            let mut steps = 0usize;
            while off >= src.lens[b] && steps < 4 {
                off -= src.lens[b];
                b += 1;
                steps += 1;
                ff_total += 1;
            }
            if off >= src.lens[b] {
                let target = src.starts[b] + off;
                let (fb, fo) = locate_pos(&src.starts, target);
                b = fb;
                off = fo;
                ff_total += 1;
            }
        }
        let lo = split_start[b] as usize;
        let hi = split_start[b + 1] as usize;
        let nb = if hi - lo <= 4 {
            let mut cur = lo;
            while off >= dst.lens[cur] {
                off -= dst.lens[cur];
                cur += 1;
                ff_total += 1;
            }
            cur
        } else {
            let target = dst.starts[lo] + off;
            let rel = dst.starts[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - dst.starts[cur];
            ff_total += 1;
            cur
        };
        dst.dest.push(pack_dest(nb as u32, off));
    }

    if let Some(st) = stats {
        st.square_remap_ff_total += ff_total;
    }
    Ok(())
}

/// Exact move-pointer band squaring `M_8 -> M_{16}` (`u128` 16-byte inline words).
pub fn square_8_to_16(
    src: &mut MoveTable64,
    dst: &mut MoveTable128,
    split_start: &mut Vec<u32>,
    tmp_band: &mut Vec<u32>,
    tmp_off: &mut Vec<u32>,
    stats: Option<&mut BuildStats>,
) -> Result<(), MoveError> {
    assert_eq!(src.k, 8);
    let b_cnt = src.num_bands;
    if src.starts.len() != b_cnt + 1 {
        fill_starts_64(src);
    }

    dst.n = src.n;
    dst.k = 16;
    dst.lens.clear();
    dst.dest.clear();
    dst.words.clear();
    dst.starts.clear();
    split_start.clear();
    split_start.reserve(b_cnt + 1);
    tmp_band.clear();
    tmp_off.clear();

    let est = b_cnt.saturating_mul(3) / 2 + 16;
    dst.lens.reserve(est);
    dst.dest.reserve(est);
    dst.words.reserve(est);
    tmp_band.reserve(est);
    tmp_off.reserve(est);

    for i in 0..b_cnt {
        split_start.push(dst.lens.len() as u32);
        let wi_shifted = (src.words[i] as u128) << 64;
        let mut rem = src.lens[i];
        let di = src.dest[i];
        let mut j = unpack_dest_band(di);
        let mut off = unpack_dest_off(di);

        while rem > 0 {
            let avail = src.lens[j] - off;
            let take = rem.min(avail);

            dst.lens.push(take);
            dst.words.push(wi_shifted | (src.words[j] as u128));

            let dj = src.dest[j];
            let tb = unpack_dest_band(dj);
            let toff = unpack_dest_off(dj) + off;
            tmp_band.push(tb as u32);
            tmp_off.push(toff);

            rem -= take;
            off = 0;
            j += 1;
        }
    }
    split_start.push(dst.lens.len() as u32);
    let out_b = dst.lens.len();
    if out_b >= (1 << 24) {
        return Err(MoveError::TooManyBands(out_b));
    }
    dst.num_bands = out_b;
    fill_starts_128(dst);

    let mut ff_total = 0usize;
    for u in 0..out_b {
        let mut b = tmp_band[u] as usize;
        let mut off = tmp_off[u];
        if off >= src.lens[b] {
            let mut steps = 0usize;
            while off >= src.lens[b] && steps < 4 {
                off -= src.lens[b];
                b += 1;
                steps += 1;
                ff_total += 1;
            }
            if off >= src.lens[b] {
                let target = src.starts[b] + off;
                let (fb, fo) = locate_pos(&src.starts, target);
                b = fb;
                off = fo;
                ff_total += 1;
            }
        }
        let lo = split_start[b] as usize;
        let hi = split_start[b + 1] as usize;
        let nb = if hi - lo <= 4 {
            let mut cur = lo;
            while off >= dst.lens[cur] {
                off -= dst.lens[cur];
                cur += 1;
                ff_total += 1;
            }
            cur
        } else {
            let target = dst.starts[lo] + off;
            let rel = dst.starts[lo..hi].partition_point(|&s| s <= target) - 1;
            let cur = lo + rel;
            off = target - dst.starts[cur];
            ff_total += 1;
            cur
        };
        dst.dest.push(pack_dest(nb as u32, off));
    }

    if let Some(st) = stats {
        st.square_remap_ff_total += ff_total;
    }
    Ok(())
}

/// Exact linear-array `d`-balancing for `MoveTable128`.
pub fn balance_d_128(
    src: &mut MoveTable128,
    split_start: &mut Vec<u32>,
    d: usize,
    mut stats: Option<&mut BuildStats>,
) {
    assert!(d >= 2);
    let b0 = src.num_bands;
    if let Some(st) = stats.as_deref_mut() {
        st.bands_before_balance = b0;
    }
    if b0 <= 2 * d {
        return;
    }
    let threshold = 2 * d;
    let mut dst = MoveTable128::default();
    let mut passes = 0usize;
    let mut total_splits = 0usize;

    loop {
        let b_cnt = src.num_bands;
        dst.n = src.n;
        dst.k = src.k;
        dst.lens.clear();
        dst.dest.clear();
        dst.words.clear();
        dst.starts.clear();
        split_start.clear();
        split_start.reserve(b_cnt + 1);

        let mut pass_splits = 0usize;
        for i in 0..b_cnt {
            split_start.push(dst.lens.len() as u32);
            let len = src.lens[i];
            let word = src.words[i];
            let packed = src.dest[i];
            let db0 = unpack_dest_band(packed);
            let doff0 = unpack_dest_off(packed);

            let mut b = db0;
            let mut rem = doff0 + len;
            let mut span = 0usize;
            while rem > src.lens[b] {
                rem -= src.lens[b];
                b += 1;
                span += 1;
                if span >= threshold {
                    break;
                }
            }

            if span < threshold {
                dst.lens.push(len);
                dst.dest.push(packed);
                dst.words.push(word);
            } else {
                let mut cur_b = db0;
                let mut cur_off = doff0;
                let mut cur_rem = len;
                loop {
                    let mut tb = cur_b;
                    let mut trem = cur_off + cur_rem;
                    let mut tspan = 0usize;
                    while trem > src.lens[tb] {
                        trem -= src.lens[tb];
                        tb += 1;
                        tspan += 1;
                        if tspan >= threshold {
                            break;
                        }
                    }
                    if tspan < threshold {
                        dst.lens.push(cur_rem);
                        dst.dest.push(pack_dest(cur_b as u32, cur_off));
                        dst.words.push(word);
                        break;
                    }
                    let mut piece_len = src.lens[cur_b] - cur_off;
                    for step in 1..d {
                        piece_len += src.lens[cur_b + step];
                    }
                    dst.lens.push(piece_len);
                    dst.dest.push(pack_dest(cur_b as u32, cur_off));
                    dst.words.push(word);

                    cur_b += d;
                    cur_off = 0;
                    cur_rem -= piece_len;
                    pass_splits += 1;
                }
            }
        }
        split_start.push(dst.lens.len() as u32);
        dst.num_bands = dst.lens.len();

        if pass_splits == 0 {
            break;
        }
        passes += 1;
        total_splits += pass_splits;

        fill_starts_128(&mut dst);

        let new_b = dst.num_bands;
        for u in 0..new_b {
            let p = dst.dest[u];
            let old_b = unpack_dest_band(p);
            let mut off = unpack_dest_off(p);
            let lo = split_start[old_b] as usize;
            let hi = split_start[old_b + 1] as usize;
            let nb = if hi - lo <= 8 {
                let mut cur = lo;
                while off >= dst.lens[cur] {
                    off -= dst.lens[cur];
                    cur += 1;
                }
                cur
            } else {
                let target = dst.starts[lo] + off;
                let rel = dst.starts[lo..hi].partition_point(|&s| s <= target) - 1;
                let cur = lo + rel;
                off = target - dst.starts[cur];
                cur
            };
            dst.dest[u] = pack_dest(nb as u32, off);
        }

        std::mem::swap(src, &mut dst);
    }

    if let Some(st) = stats {
        st.bands_after_balance = src.num_bands;
        st.balance_passes = passes;
        st.balance_splits = total_splits;
    }
}

/// Compute `starts[0..=B]` from `lens[0..B]`.
pub fn fill_starts_64(t: &mut MoveTable64) {
    t.starts.clear();
    t.starts.reserve(t.num_bands + 1);
    let mut acc = 0u32;
    for &l in &t.lens[..t.num_bands] {
        t.starts.push(acc);
        acc += l;
    }
    t.starts.push(acc);
}

/// Compute `starts[0..=B]` for `MoveTable128`.
pub fn fill_starts_128(t: &mut MoveTable128) {
    t.starts.clear();
    t.starts.reserve(t.num_bands + 1);
    let mut acc = 0u32;
    for &l in &t.lens[..t.num_bands] {
        t.starts.push(acc);
        acc += l;
    }
    t.starts.push(acc);
}

/// Locate `(band, off)` containing row `pos` using `starts` (binary search, `O(log B)`).
#[inline]
pub fn locate_pos(starts: &[u32], pos: u32) -> (usize, u32) {
    let idx = starts.partition_point(|&s| s <= pos) - 1;
    (idx, pos - starts[idx])
}

/// Single step in `M_1` (used only for `<= S*k` sentinel positions; `< 1 us` total).
#[inline]
pub fn step_m1(m1: &MoveTable64, mut b: usize, mut off: u32) -> (usize, u32, u32) {
    let d = m1.dest[b];
    b = unpack_dest_band(d);
    off += unpack_dest_off(d);
    while off >= m1.lens[b] {
        off -= m1.lens[b];
        b += 1;
    }
    let pos = m1.starts[b] + off;
    (b, off, pos)
}

/// Pack `MoveTable64` (with `k == 8` and `n < 2^20`, `B < 2^20`) into compact 16-byte AoS bands.
pub fn pack_aos8(src: &MoveTable64, out: &mut Vec<PackedBand8>) -> bool {
    if src.k != 8 || src.n >= (1 << 20) || src.num_bands >= (1 << 20) {
        return false;
    }
    out.clear();
    out.reserve(src.num_bands);
    for i in 0..src.num_bands {
        let d = src.dest[i];
        let flag = d & FLAG_SENTINEL;
        let db = unpack_dest_band(d) as u32;
        let doff = unpack_dest_off(d);
        let len = src.lens[i];
        out.push(PackedBand8 {
            meta: pack_meta20(db, doff, len) | flag,
            word: src.words[i],
        });
    }
    true
}
