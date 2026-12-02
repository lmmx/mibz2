//! Exact single-lane and K-lane k-window band-sentinel emission (Theorem 4)
//! for `MoveTable64` (`k in {1, 2, 4, 8}`), `PackedBand8`, and `MoveTable128` (`k = 16`).
//!
//! All walks emit forward-ordered bytes directly into backward-filling 16 KiB slabs,
//! eliminating any byte-reversal pass, and match `mibz2::bwt::walk` byte-for-byte even
//! on arbitrary periodic/multicycle permutations where `L_cycle` does not divide `n`.

use crate::move_table::{
    fill_starts_128, fill_starts_64, locate_pos, pack_aos8, step_m1, unpack_dest_band,
    unpack_dest_off, unpack_meta20, MoveError, MoveTable128, MoveTable64, PackedBand8,
    FLAG_SENTINEL,
};

const SLAB_BYTES: usize = 16384;

/// Anchor k-window coordinates captured from `M_1` before squaring drops `M_1`.
#[derive(Debug, Clone, Default)]
pub struct AnchorPlan {
    /// Target step width `k`.
    pub k: usize,
    /// If `orig_ptr` lies on a short cycle of length `m < k`, stores the exact forward-ordered
    /// period `cycle_bytes[0..m]` directly so emission tiles it in O(n) without multi-lane.
    pub short_cycle_bytes: Vec<u8>,
    /// Accepted anchor starting row positions (`anchor_pos[0] == orig_ptr`).
    pub anchor_pos: Vec<u32>,
    /// All tagged positions `(pos, anchor_id, phase)` where `pos == LF^{phase}(anchor_pos[anchor_id])`.
    /// Distinct `pos` values guaranteed across all accepted anchors.
    pub tagged_pos: Vec<(u32, u16, u8)>,
}

/// Sentinel entry resolved to `(band, off)` in the final `M_k` table.
#[derive(Debug, Clone, Copy)]
struct BandSentinel {
    band: u32,
    off: u32,
    anchor: u16,
    phase: u8,
}

/// Reusable emission scratch (slab pool + anchor metadata).
#[derive(Debug, Default)]
pub struct EmitScratch {
    /// Flat pool of 16 KiB slabs (`slabs.len() % SLAB_BYTES == 0`).
    pub slabs: Vec<u8>,
    pub used_slabs: usize,
    /// Per-anchor list of `(slab_idx, start_byte, end_byte)` in emission order (chunk 0 = rightmost).
    anchor_chunks: Vec<Vec<(usize, usize, usize)>>,
    /// Per-anchor stop metadata: `(next_anchor, trim_t, net_bytes)`.
    anchor_next: Vec<(u16, u8, usize)>,
    sentinels: Vec<BandSentinel>,
    cycle_buf: Vec<u8>,
    pub peak_emit_bytes: usize,
}

impl EmitScratch {
    fn alloc_slab(&mut self) -> usize {
        let idx = self.used_slabs;
        self.used_slabs += 1;
        let need = self.used_slabs * SLAB_BYTES;
        if self.slabs.len() < need {
            self.slabs.resize(need, 0);
        }
        idx
    }

    pub fn record_peak(&mut self) {
        let cur = self.slabs.capacity() + self.cycle_buf.capacity();
        if cur > self.peak_emit_bytes {
            self.peak_emit_bytes = cur;
        }
    }
}

/// Tile a forward-ordered period `period[0..m]` into `out[0..n]` from index 0,
/// matching `mibz2::bwt::walk` (`FL`) and `mibz2::bwt::repeat_cycle`.
fn tile_period_forward(period: &[u8], n: usize, out: &mut Vec<u8>) {
    out.resize(n, 0);
    let m = period.len();
    let mut pos = 0usize;
    while pos + m <= n {
        out[pos..pos + m].copy_from_slice(period);
        pos += m;
    }
    if pos < n {
        out[pos..n].copy_from_slice(&period[..n - pos]);
    }
}

/// Sample up to `max_anchors` anchors (always including `orig_ptr` as anchor 0)
/// and trace their exact `k`-step `LF` windows using `M_1` (`< 2 us` total).
///
/// Always captures anchor 0's `k`-window (even for `max_anchors == 1`) so 1-lane
/// emission detects exact cycle closure `L_cycle < n` cleanly on multicycle BWTs.
pub fn plan_anchors_from_m1(
    m1: &MoveTable64,
    orig_ptr: u32,
    k: usize,
    max_anchors: usize,
    plan: &mut AnchorPlan,
) -> Result<(), MoveError> {
    let n = m1.n;
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    plan.k = k;
    plan.short_cycle_bytes.clear();
    plan.anchor_pos.clear();
    plan.tagged_pos.clear();

    // Always trace anchor 0 = orig_ptr for k steps in M_1.
    let (mut b, mut off) = locate_pos(&m1.starts, orig_ptr);
    let mut win = Vec::with_capacity(k);
    let mut rev_bytes = Vec::with_capacity(k);
    let mut cur_pos = orig_ptr;
    for phase in 0..k {
        if phase > 0 && cur_pos == orig_ptr {
            // orig_ptr lies on a tiny cycle of length `phase < k`!
            // `rev_bytes` holds [L[orig_ptr], L[LF(orig_ptr)], ..., L[LF^{phase-1}(orig_ptr)]].
            // Reversing gives the exact forward-ordered period [out[0], ..., out[phase-1]].
            rev_bytes.reverse();
            plan.short_cycle_bytes = rev_bytes;
            return Ok(());
        }
        rev_bytes.push((m1.words[b] & 0xFF) as u8);
        win.push((cur_pos, 0u16, phase as u8));
        if phase + 1 < k {
            let (nb, noff, npos) = step_m1(m1, b, off);
            b = nb;
            off = noff;
            cur_pos = npos;
        }
    }
    plan.anchor_pos.push(orig_ptr);
    plan.tagged_pos.extend_from_slice(&win);

    if max_anchors <= 1 || n < 4 * k * max_anchors.max(2) {
        return Ok(());
    }

    // Deterministic spread of candidate anchors across [0, n).
    let mut used_positions: Vec<u32> = plan.tagged_pos.iter().map(|&(p, _, _)| p).collect();
    used_positions.sort_unstable();

    let step = ((n as u64).wrapping_mul(0x9E37_79B9) >> 32).max(1) as usize;
    let mut cand = ((orig_ptr as usize) + n / max_anchors.max(1)) % n;

    let mut attempts = 0usize;
    let max_attempts = max_anchors * 3;
    while plan.anchor_pos.len() < max_anchors && attempts < max_attempts {
        attempts += 1;
        let start_pos = cand as u32;
        cand = (cand + step.max(n / max_anchors).max(1)) % n;

        if used_positions.binary_search(&start_pos).is_ok() {
            continue;
        }

        // Trace k-window from start_pos; reject if it hits any already-tagged pos or loops < k.
        win.clear();
        let (mut cb, mut coff) = locate_pos(&m1.starts, start_pos);
        let mut cpos = start_pos;
        let mut ok = true;
        let aid = plan.anchor_pos.len() as u16;
        for phase in 0..k {
            if used_positions.binary_search(&cpos).is_ok()
                || win.iter().any(|&(wp, _, _)| wp == cpos)
            {
                ok = false;
                break;
            }
            win.push((cpos, aid, phase as u8));
            if phase + 1 < k {
                let (nb, noff, npos) = step_m1(m1, cb, coff);
                cb = nb;
                coff = noff;
                cpos = npos;
            }
        }
        if ok {
            plan.anchor_pos.push(start_pos);
            for &(p, a, ph) in &win {
                plan.tagged_pos.push((p, a, ph));
                let ins = used_positions.partition_point(|&x| x < p);
                used_positions.insert(ins, p);
            }
        }
    }
    Ok(())
}

#[inline]
fn lookup_sentinel(sentinels: &[BandSentinel], band: u32, off: u32) -> Option<(u16, u8)> {
    let mut idx = sentinels.partition_point(|s| s.band < band);
    while idx < sentinels.len() && sentinels[idx].band == band {
        if sentinels[idx].off == off {
            return Some((sentinels[idx].anchor, sentinels[idx].phase));
        }
        idx += 1;
    }
    None
}

/// Exact 1-lane walk for `MoveTable64` (`k in {1, 2, 4, 8}`), exact on arbitrary multicycle BWTs.
pub fn emit_1lane_64(
    t: &mut MoveTable64,
    plan: &AnchorPlan,
    orig_ptr: u32,
    scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    let n = t.n;
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    if !plan.short_cycle_bytes.is_empty() {
        tile_period_forward(&plan.short_cycle_bytes, n, out);
        return Ok(());
    }

    let k = t.k;
    fill_starts_64(t);

    // Tag anchor 0's k-window so we detect exact cycle closure even when L_cycle < n.
    scratch.sentinels.clear();
    for &(pos, anchor, phase) in &plan.tagged_pos {
        if anchor == 0 {
            let (band, off) = locate_pos(&t.starts, pos);
            t.dest[band] |= FLAG_SENTINEL;
            scratch.sentinels.push(BandSentinel {
                band: band as u32,
                off,
                anchor: 0,
                phase,
            });
        }
    }
    scratch
        .sentinels
        .sort_unstable_by_key(|s| (s.band, s.off));

    let (mut b, mut off) = locate_pos(&t.starts, orig_ptr);
    out.resize(n, 0);

    let lens = &t.lens[..t.num_bands];
    let dest = &t.dest[..t.num_bands];
    let words = &t.words[..t.num_bands];

    // Write backward from end of `out` until anchor 0's k-window is hit.
    let mut pos = n;
    let mut emitted = 0usize;
    let mut hit_phase: Option<u8> = None;

    while pos >= k {
        pos -= k;
        let w = words[b].to_le_bytes();
        out[pos..pos + k].copy_from_slice(&w[..k]);
        emitted += k;

        let d = dest[b];
        b = unpack_dest_band(d);
        off += unpack_dest_off(d);
        while off >= lens[b] {
            off -= lens[b];
            b += 1;
        }
        if (dest[b] & FLAG_SENTINEL) != 0 {
            if let Some((_, ph)) = lookup_sentinel(&scratch.sentinels, b as u32, off) {
                hit_phase = Some(ph);
                break;
            }
        }
    }

    // Clear sentinel flags after checking one extra step if needed.
    let mut final_w = [0u8; 8];
    let mut took_extra = false;
    if hit_phase.is_none() && pos > 0 {
        took_extra = true;
        final_w = words[b].to_le_bytes();
        emitted += k;
        let d = dest[b];
        b = unpack_dest_band(d);
        off += unpack_dest_off(d);
        while off >= lens[b] {
            off -= lens[b];
            b += 1;
        }
        if (dest[b] & FLAG_SENTINEL) != 0 {
            if let Some((_, ph)) = lookup_sentinel(&scratch.sentinels, b as u32, off) {
                hit_phase = Some(ph);
            }
        }
    }

    for s in &scratch.sentinels {
        t.dest[s.band as usize] &= !FLAG_SENTINEL;
    }

    if let Some(ph) = hit_phase {
        let cycle_len = emitted - (ph as usize);
        if cycle_len == n {
            if pos > 0 {
                out[0..pos].copy_from_slice(&final_w[k - pos..k]);
            }
        } else if !took_extra {
            // Closed inside the main loop (pos was already updated).
            scratch.cycle_buf.clear();
            scratch
                .cycle_buf
                .extend_from_slice(&out[pos + (ph as usize)..n]);
            tile_period_forward(&scratch.cycle_buf, n, out);
        } else {
            // Closed on the extra final step: cycle_len = (n - pos) + (k - ph) < n.
            let extra = k - (ph as usize);
            scratch.cycle_buf.clear();
            scratch.cycle_buf.extend_from_slice(&final_w[k - extra..k]);
            scratch.cycle_buf.extend_from_slice(&out[pos..n]);
            debug_assert_eq!(scratch.cycle_buf.len(), cycle_len);
            tile_period_forward(&scratch.cycle_buf, n, out);
        }
    } else if pos > 0 {
        out[0..pos].copy_from_slice(&final_w[k - pos..k]);
    }
    Ok(())
}

/// Exact 1-lane walk for `MoveTable128` (`k = 16`), exact on arbitrary multicycle BWTs.
pub fn emit_1lane_128(
    t: &mut MoveTable128,
    plan: &AnchorPlan,
    orig_ptr: u32,
    scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    let n = t.n;
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    if !plan.short_cycle_bytes.is_empty() {
        tile_period_forward(&plan.short_cycle_bytes, n, out);
        return Ok(());
    }

    fill_starts_128(t);
    scratch.sentinels.clear();
    for &(pos, anchor, phase) in &plan.tagged_pos {
        if anchor == 0 {
            let (band, off) = locate_pos(&t.starts, pos);
            t.dest[band] |= FLAG_SENTINEL;
            scratch.sentinels.push(BandSentinel {
                band: band as u32,
                off,
                anchor: 0,
                phase,
            });
        }
    }
    scratch
        .sentinels
        .sort_unstable_by_key(|s| (s.band, s.off));

    let (mut b, mut off) = locate_pos(&t.starts, orig_ptr);
    out.resize(n, 0);

    let lens = &t.lens[..t.num_bands];
    let dest = &t.dest[..t.num_bands];
    let words = &t.words[..t.num_bands];

    let mut pos = n;
    let mut emitted = 0usize;
    let mut hit_phase: Option<u8> = None;

    while pos >= 16 {
        pos -= 16;
        let w = words[b].to_le_bytes();
        out[pos..pos + 16].copy_from_slice(&w);
        emitted += 16;

        let d = dest[b];
        b = unpack_dest_band(d);
        off += unpack_dest_off(d);
        while off >= lens[b] {
            off -= lens[b];
            b += 1;
        }
        if (dest[b] & FLAG_SENTINEL) != 0 {
            if let Some((_, ph)) = lookup_sentinel(&scratch.sentinels, b as u32, off) {
                hit_phase = Some(ph);
                break;
            }
        }
    }

    let mut final_w = [0u8; 16];
    let mut took_extra = false;
    if hit_phase.is_none() && pos > 0 {
        took_extra = true;
        final_w = words[b].to_le_bytes();
        emitted += 16;
        let d = dest[b];
        b = unpack_dest_band(d);
        off += unpack_dest_off(d);
        while off >= lens[b] {
            off -= lens[b];
            b += 1;
        }
        if (dest[b] & FLAG_SENTINEL) != 0 {
            if let Some((_, ph)) = lookup_sentinel(&scratch.sentinels, b as u32, off) {
                hit_phase = Some(ph);
            }
        }
    }

    for s in &scratch.sentinels {
        t.dest[s.band as usize] &= !FLAG_SENTINEL;
    }

    if let Some(ph) = hit_phase {
        let cycle_len = emitted - (ph as usize);
        if cycle_len == n {
            if pos > 0 {
                out[0..pos].copy_from_slice(&final_w[16 - pos..16]);
            }
        } else if !took_extra {
            scratch.cycle_buf.clear();
            scratch
                .cycle_buf
                .extend_from_slice(&out[pos + (ph as usize)..n]);
            tile_period_forward(&scratch.cycle_buf, n, out);
        } else {
            let extra = 16 - (ph as usize);
            scratch.cycle_buf.clear();
            scratch.cycle_buf.extend_from_slice(&final_w[16 - extra..16]);
            scratch.cycle_buf.extend_from_slice(&out[pos..n]);
            debug_assert_eq!(scratch.cycle_buf.len(), cycle_len);
            tile_period_forward(&scratch.cycle_buf, n, out);
        }
    } else if pos > 0 {
        out[0..pos].copy_from_slice(&final_w[16 - pos..16]);
    }
    Ok(())
}

/// Stitch completed anchor chunks starting from anchor 0 (`orig_ptr`) into `out[0..n]`.
/// Exact for single-cycle, periodic, and multicycle BWTs.
fn stitch_anchors(n: usize, scratch: &mut EmitScratch, out: &mut Vec<u8>) {
    let mut chain: Vec<usize> = Vec::with_capacity(scratch.anchor_next.len());
    let mut cur = 0usize;
    let mut cycle_len = 0usize;
    loop {
        chain.push(cur);
        let (next_a, _, net) = scratch.anchor_next[cur];
        cycle_len += net;
        cur = next_a as usize;
        if cur == 0 {
            break;
        }
    }

    if cycle_len == n {
        out.resize(n, 0);
        let mut write_end = n;
        for &aid in &chain {
            let (_, trim_t, _) = scratch.anchor_next[aid];
            let chunks = &scratch.anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    out[write_end..write_end + len]
                        .copy_from_slice(&scratch.slabs[base + adj_start..base + s_end]);
                }
            }
        }
        debug_assert_eq!(write_end, 0);
    } else {
        // Multicycle / periodic BWT where orig_ptr's cycle has length `cycle_len < n`.
        // Assemble exact forward-ordered period, then tile FORWARD from out[0..n].
        scratch.cycle_buf.resize(cycle_len, 0);
        let mut write_end = cycle_len;
        for &aid in &chain {
            let (_, trim_t, _) = scratch.anchor_next[aid];
            let chunks = &scratch.anchor_chunks[aid];
            let last_idx = chunks.len() - 1;
            for (ci, &(slab_idx, s_start, s_end)) in chunks.iter().enumerate() {
                let adj_start = if ci == last_idx {
                    s_start + (trim_t as usize)
                } else {
                    s_start
                };
                let len = s_end - adj_start;
                if len > 0 {
                    write_end -= len;
                    let base = slab_idx * SLAB_BYTES;
                    scratch.cycle_buf[write_end..write_end + len]
                        .copy_from_slice(&scratch.slabs[base + adj_start..base + s_end]);
                }
            }
        }
        debug_assert_eq!(write_end, 0);
        tile_period_forward(&scratch.cycle_buf, n, out);
    }
}

/// Exact `K`-lane k-window band-sentinel walk for `MoveTable64` (`K` in `{4, 8, 16}`, `STEP` in `{1, 2, 4, 8}`).
pub fn emit_klane_64<const K: usize, const STEP: usize>(
    t: &mut MoveTable64,
    plan: &AnchorPlan,
    orig_ptr: u32,
    scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    assert_eq!(t.k, STEP);
    if !plan.short_cycle_bytes.is_empty() || plan.anchor_pos.len() < 2 {
        return emit_1lane_64(t, plan, orig_ptr, scratch, out);
    }

    fill_starts_64(t);
    let num_anchors = plan.anchor_pos.len();
    scratch.sentinels.clear();
    scratch.sentinels.reserve(plan.tagged_pos.len());
    for &(pos, anchor, phase) in &plan.tagged_pos {
        let (band, off) = locate_pos(&t.starts, pos);
        t.dest[band] |= FLAG_SENTINEL;
        scratch.sentinels.push(BandSentinel {
            band: band as u32,
            off,
            anchor,
            phase,
        });
    }
    scratch
        .sentinels
        .sort_unstable_by_key(|s| (s.band, s.off));

    let mut start_coords: Vec<(usize, u32)> = Vec::with_capacity(num_anchors);
    for &pos in &plan.anchor_pos {
        start_coords.push(locate_pos(&t.starts, pos));
    }

    scratch.used_slabs = 0;
    scratch.anchor_chunks.resize_with(num_anchors, Vec::new);
    for v in &mut scratch.anchor_chunks[..num_anchors] {
        v.clear();
    }
    scratch.anchor_next.clear();
    scratch.anchor_next.resize(num_anchors, (0, 0, 0));

    #[derive(Clone, Copy)]
    struct Lane {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        slab: usize,
        cursor: usize,
        emitted: usize,
    }

    let mut lanes = [Lane {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        slab: 0,
        cursor: SLAB_BYTES,
        emitted: 0,
    }; K];

    let mut next_anchor_to_start = 0usize;
    let mut active_count = 0usize;
    for lane in &mut lanes {
        if next_anchor_to_start < num_anchors {
            let aid = next_anchor_to_start;
            next_anchor_to_start += 1;
            let (b, o) = start_coords[aid];
            let slab = scratch.alloc_slab();
            *lane = Lane {
                active: true,
                anchor: aid,
                band: b,
                off: o,
                slab,
                cursor: SLAB_BYTES,
                emitted: 0,
            };
            active_count += 1;
        }
    }

    let lens = &t.lens[..t.num_bands];
    let dest = &t.dest[..t.num_bands];
    let words = &t.words[..t.num_bands];

    while active_count == K {
        let mut any_event = false;
        for lane in &mut lanes {
            let b = lane.band;
            let d = dest[b];
            let w = words[b].to_le_bytes();

            lane.cursor -= STEP;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + STEP].copy_from_slice(&w[..STEP]);
            lane.emitted += STEP;

            let mut nb = unpack_dest_band(d);
            let mut noff = lane.off + unpack_dest_off(d);
            while noff >= lens[nb] {
                noff -= lens[nb];
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;

            if ((dest[nb] & FLAG_SENTINEL) != 0) || lane.cursor < STEP {
                any_event = true;
            }
        }

        if any_event {
            for lane in &mut lanes {
                let hit = if (dest[lane.band] & FLAG_SENTINEL) != 0 {
                    lookup_sentinel(&scratch.sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.cursor < SLAB_BYTES {
                        scratch.anchor_chunks[lane.anchor].push((
                            lane.slab,
                            lane.cursor,
                            SLAB_BYTES,
                        ));
                    }
                    scratch.anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));

                    if next_anchor_to_start < num_anchors {
                        let aid = next_anchor_to_start;
                        next_anchor_to_start += 1;
                        let (b, o) = start_coords[aid];
                        let slab = scratch.alloc_slab();
                        *lane = Lane {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            slab,
                            cursor: SLAB_BYTES,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.cursor < STEP {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    lane.slab = scratch.alloc_slab();
                    lane.cursor = SLAB_BYTES;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let b = lane.band;
            let d = dest[b];
            let w = words[b].to_le_bytes();

            lane.cursor -= STEP;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + STEP].copy_from_slice(&w[..STEP]);
            lane.emitted += STEP;

            let mut nb = unpack_dest_band(d);
            let mut noff = lane.off + unpack_dest_off(d);
            while noff >= lens[nb] {
                noff -= lens[nb];
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;

            let hit = if (dest[nb] & FLAG_SENTINEL) != 0 {
                lookup_sentinel(&scratch.sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.cursor < SLAB_BYTES {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                }
                scratch.anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.cursor < STEP {
                scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                lane.slab = scratch.alloc_slab();
                lane.cursor = SLAB_BYTES;
            }
        }
    }

    for s in &scratch.sentinels {
        t.dest[s.band as usize] &= !FLAG_SENTINEL;
    }

    scratch.record_peak();
    stitch_anchors(t.n, scratch, out);
    Ok(())
}

/// Compact 16-byte AoS `PackedBand8` `K`-lane walk (1 cache line = 4 bands; 1 load fetches word + dest).
pub fn emit_klane_aos8<const K: usize>(
    t: &mut MoveTable64,
    packed: &mut Vec<PackedBand8>,
    plan: &AnchorPlan,
    orig_ptr: u32,
    scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    assert_eq!(t.k, 8);
    if !plan.short_cycle_bytes.is_empty() || plan.anchor_pos.len() < 2 {
        return emit_1lane_64(t, plan, orig_ptr, scratch, out);
    }

    fill_starts_64(t);
    let num_anchors = plan.anchor_pos.len();
    scratch.sentinels.clear();
    scratch.sentinels.reserve(plan.tagged_pos.len());
    for &(pos, anchor, phase) in &plan.tagged_pos {
        let (band, off) = locate_pos(&t.starts, pos);
        t.dest[band] |= FLAG_SENTINEL;
        scratch.sentinels.push(BandSentinel {
            band: band as u32,
            off,
            anchor,
            phase,
        });
    }
    scratch
        .sentinels
        .sort_unstable_by_key(|s| (s.band, s.off));

    if !pack_aos8(t, packed) {
        for s in &scratch.sentinels {
            t.dest[s.band as usize] &= !FLAG_SENTINEL;
        }
        return emit_klane_64::<K, 8>(t, plan, orig_ptr, scratch, out);
    }

    let mut start_coords: Vec<(usize, u32)> = Vec::with_capacity(num_anchors);
    for &pos in &plan.anchor_pos {
        start_coords.push(locate_pos(&t.starts, pos));
    }

    scratch.used_slabs = 0;
    scratch.anchor_chunks.resize_with(num_anchors, Vec::new);
    for v in &mut scratch.anchor_chunks[..num_anchors] {
        v.clear();
    }
    scratch.anchor_next.clear();
    scratch.anchor_next.resize(num_anchors, (0, 0, 0));

    #[derive(Clone, Copy)]
    struct Lane {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        slab: usize,
        cursor: usize,
        emitted: usize,
    }

    let mut lanes = [Lane {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        slab: 0,
        cursor: SLAB_BYTES,
        emitted: 0,
    }; K];

    let mut next_anchor_to_start = 0usize;
    let mut active_count = 0usize;
    for lane in &mut lanes {
        if next_anchor_to_start < num_anchors {
            let aid = next_anchor_to_start;
            next_anchor_to_start += 1;
            let (b, o) = start_coords[aid];
            let slab = scratch.alloc_slab();
            *lane = Lane {
                active: true,
                anchor: aid,
                band: b,
                off: o,
                slab,
                cursor: SLAB_BYTES,
                emitted: 0,
            };
            active_count += 1;
        }
    }

    let bands: &[PackedBand8] = packed;
    while active_count == K {
        let mut any_event = false;
        for lane in &mut lanes {
            let entry = bands[lane.band];
            let w = entry.word.to_le_bytes();
            lane.cursor -= 8;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + 8].copy_from_slice(&w);
            lane.emitted += 8;

            let (mut nb, doff, _) = unpack_meta20(entry.meta);
            let mut noff = lane.off + doff;
            loop {
                let nmeta = bands[nb].meta;
                let nlen = ((nmeta >> 40) & ((1u64 << 20) - 1)) as u32;
                if noff < nlen {
                    if (nmeta & FLAG_SENTINEL) != 0 {
                        any_event = true;
                    }
                    break;
                }
                noff -= nlen;
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;
            if lane.cursor < 8 {
                any_event = true;
            }
        }

        if any_event {
            for lane in &mut lanes {
                let hit = if (bands[lane.band].meta & FLAG_SENTINEL) != 0 {
                    lookup_sentinel(&scratch.sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.cursor < SLAB_BYTES {
                        scratch.anchor_chunks[lane.anchor].push((
                            lane.slab,
                            lane.cursor,
                            SLAB_BYTES,
                        ));
                    }
                    scratch.anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));

                    if next_anchor_to_start < num_anchors {
                        let aid = next_anchor_to_start;
                        next_anchor_to_start += 1;
                        let (b, o) = start_coords[aid];
                        let slab = scratch.alloc_slab();
                        *lane = Lane {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            slab,
                            cursor: SLAB_BYTES,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.cursor < 8 {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    lane.slab = scratch.alloc_slab();
                    lane.cursor = SLAB_BYTES;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let entry = bands[lane.band];
            let w = entry.word.to_le_bytes();
            lane.cursor -= 8;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + 8].copy_from_slice(&w);
            lane.emitted += 8;

            let (mut nb, doff, _) = unpack_meta20(entry.meta);
            let mut noff = lane.off + doff;
            loop {
                let nmeta = bands[nb].meta;
                let nlen = ((nmeta >> 40) & ((1u64 << 20) - 1)) as u32;
                if noff < nlen {
                    break;
                }
                noff -= nlen;
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;

            let hit = if (bands[nb].meta & FLAG_SENTINEL) != 0 {
                lookup_sentinel(&scratch.sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.cursor < SLAB_BYTES {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                }
                scratch.anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.cursor < 8 {
                scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                lane.slab = scratch.alloc_slab();
                lane.cursor = SLAB_BYTES;
            }
        }
    }

    for s in &scratch.sentinels {
        t.dest[s.band as usize] &= !FLAG_SENTINEL;
    }

    scratch.record_peak();
    stitch_anchors(t.n, scratch, out);
    Ok(())
}

/// Exact `K`-lane k-window band-sentinel walk for `MoveTable128` (`k = 16`).
pub fn emit_klane_128<const K: usize>(
    t: &mut MoveTable128,
    plan: &AnchorPlan,
    orig_ptr: u32,
    scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    assert_eq!(t.k, 16);
    if !plan.short_cycle_bytes.is_empty() || plan.anchor_pos.len() < 2 {
        return emit_1lane_128(t, plan, orig_ptr, scratch, out);
    }

    fill_starts_128(t);
    let num_anchors = plan.anchor_pos.len();
    scratch.sentinels.clear();
    scratch.sentinels.reserve(plan.tagged_pos.len());
    for &(pos, anchor, phase) in &plan.tagged_pos {
        let (band, off) = locate_pos(&t.starts, pos);
        t.dest[band] |= FLAG_SENTINEL;
        scratch.sentinels.push(BandSentinel {
            band: band as u32,
            off,
            anchor,
            phase,
        });
    }
    scratch
        .sentinels
        .sort_unstable_by_key(|s| (s.band, s.off));

    let mut start_coords: Vec<(usize, u32)> = Vec::with_capacity(num_anchors);
    for &pos in &plan.anchor_pos {
        start_coords.push(locate_pos(&t.starts, pos));
    }

    scratch.used_slabs = 0;
    scratch.anchor_chunks.resize_with(num_anchors, Vec::new);
    for v in &mut scratch.anchor_chunks[..num_anchors] {
        v.clear();
    }
    scratch.anchor_next.clear();
    scratch.anchor_next.resize(num_anchors, (0, 0, 0));

    #[derive(Clone, Copy)]
    struct Lane {
        active: bool,
        anchor: usize,
        band: usize,
        off: u32,
        slab: usize,
        cursor: usize,
        emitted: usize,
    }

    let mut lanes = [Lane {
        active: false,
        anchor: 0,
        band: 0,
        off: 0,
        slab: 0,
        cursor: SLAB_BYTES,
        emitted: 0,
    }; K];

    let mut next_anchor_to_start = 0usize;
    let mut active_count = 0usize;
    for lane in &mut lanes {
        if next_anchor_to_start < num_anchors {
            let aid = next_anchor_to_start;
            next_anchor_to_start += 1;
            let (b, o) = start_coords[aid];
            let slab = scratch.alloc_slab();
            *lane = Lane {
                active: true,
                anchor: aid,
                band: b,
                off: o,
                slab,
                cursor: SLAB_BYTES,
                emitted: 0,
            };
            active_count += 1;
        }
    }

    let lens = &t.lens[..t.num_bands];
    let dest = &t.dest[..t.num_bands];
    let words = &t.words[..t.num_bands];

    while active_count == K {
        let mut any_event = false;
        for lane in &mut lanes {
            let b = lane.band;
            let d = dest[b];
            let w = words[b].to_le_bytes();

            lane.cursor -= 16;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + 16].copy_from_slice(&w);
            lane.emitted += 16;

            let mut nb = unpack_dest_band(d);
            let mut noff = lane.off + unpack_dest_off(d);
            while noff >= lens[nb] {
                noff -= lens[nb];
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;

            if ((dest[nb] & FLAG_SENTINEL) != 0) || lane.cursor < 16 {
                any_event = true;
            }
        }

        if any_event {
            for lane in &mut lanes {
                let hit = if (dest[lane.band] & FLAG_SENTINEL) != 0 {
                    lookup_sentinel(&scratch.sentinels, lane.band as u32, lane.off)
                } else {
                    None
                };
                if let Some((target_anchor, phase)) = hit {
                    if lane.cursor < SLAB_BYTES {
                        scratch.anchor_chunks[lane.anchor].push((
                            lane.slab,
                            lane.cursor,
                            SLAB_BYTES,
                        ));
                    }
                    scratch.anchor_next[lane.anchor] =
                        (target_anchor, phase, lane.emitted - (phase as usize));

                    if next_anchor_to_start < num_anchors {
                        let aid = next_anchor_to_start;
                        next_anchor_to_start += 1;
                        let (b, o) = start_coords[aid];
                        let slab = scratch.alloc_slab();
                        *lane = Lane {
                            active: true,
                            anchor: aid,
                            band: b,
                            off: o,
                            slab,
                            cursor: SLAB_BYTES,
                            emitted: 0,
                        };
                    } else {
                        lane.active = false;
                        active_count -= 1;
                    }
                } else if lane.cursor < 16 {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                    lane.slab = scratch.alloc_slab();
                    lane.cursor = SLAB_BYTES;
                }
            }
        }
    }

    while active_count > 0 {
        for lane in &mut lanes {
            if !lane.active {
                continue;
            }
            let b = lane.band;
            let d = dest[b];
            let w = words[b].to_le_bytes();

            lane.cursor -= 16;
            let base = lane.slab * SLAB_BYTES + lane.cursor;
            scratch.slabs[base..base + 16].copy_from_slice(&w);
            lane.emitted += 16;

            let mut nb = unpack_dest_band(d);
            let mut noff = lane.off + unpack_dest_off(d);
            while noff >= lens[nb] {
                noff -= lens[nb];
                nb += 1;
            }
            lane.band = nb;
            lane.off = noff;

            let hit = if (dest[nb] & FLAG_SENTINEL) != 0 {
                lookup_sentinel(&scratch.sentinels, nb as u32, noff)
            } else {
                None
            };
            if let Some((target_anchor, phase)) = hit {
                if lane.cursor < SLAB_BYTES {
                    scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                }
                scratch.anchor_next[lane.anchor] =
                    (target_anchor, phase, lane.emitted - (phase as usize));
                lane.active = false;
                active_count -= 1;
            } else if lane.cursor < 16 {
                scratch.anchor_chunks[lane.anchor].push((lane.slab, lane.cursor, SLAB_BYTES));
                lane.slab = scratch.alloc_slab();
                lane.cursor = SLAB_BYTES;
            }
        }
    }

    for s in &scratch.sentinels {
        t.dest[s.band as usize] &= !FLAG_SENTINEL;
    }

    scratch.record_peak();
    stitch_anchors(t.n, scratch, out);
    Ok(())
}
