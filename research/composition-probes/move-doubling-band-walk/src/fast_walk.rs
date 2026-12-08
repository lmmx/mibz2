#![forbid(unsafe_code)]

//! Round 2 high-throughput `#![forbid(unsafe_code)]` walkers and `Move16` d-balancer:
//! - Eliminates repeated per-block `memset` (~313 MB/pass saved on 116 Wikidata blocks).
//! - Carry-forward single-load `Band16` / `Band32` loop: keeps each lane's current band entry
//!   in registers across steps, cutting hot memory accesses from 2 loads/step to 1 load/step.
//! - Compile-time `K` specialization, 64-step batching, register-resident 4-lane & 8-lane state,
//!   and combined 1-branch sign-bit guard check `(m0 | m1 | m2 | m3) < 0`.

use crate::move_table::{
    find_guard, meta_dest_band, meta_dest_off, meta_has_guard, meta_len, pack_meta,
    repeat_cycle_suffix, setup_guards, BalanceStats, Band16, Move16, MoveK, MoveScratch, GUARD_BIT,
};
use crate::varmove::{meta_depth, walk_varmove_1lane, walk_varmove_multilane, VarBand16, VarMove};

/// Resize `v` to at least `need` bytes without zeroing already-initialized bytes.
#[inline]
pub fn ensure_len_no_zero(v: &mut Vec<u8>, need: usize) {
    if v.len() < need {
        v.resize(need, 0);
    }
}

#[inline(always)]
fn grow_lane_slab(buf: &mut Vec<u8>, pos: &mut usize, min_free: usize) {
    if *pos < min_free {
        let old_len = buf.len();
        let used = old_len - *pos;
        let add = old_len.max(min_free + 4096);
        let new_len = old_len + add;
        buf.resize(new_len, 0);
        buf.copy_within(*pos..old_len, new_len - used);
        *pos = new_len - used;
    }
}

#[cold]
#[inline(never)]
fn ff_cold_band16(
    bands: &[Band16],
    mut nb: usize,
    mut noff: u32,
    mut entry: Band16,
) -> (usize, u32, Band16) {
    loop {
        let nlen = meta_len(entry.meta);
        if noff < nlen {
            return (nb, noff, entry);
        }
        noff -= nlen;
        nb += 1;
        entry = bands[nb];
    }
}

#[cold]
#[inline(never)]
fn ff_cold_var16(
    bands: &[VarBand16],
    mut nb: usize,
    mut noff: u32,
    mut entry: VarBand16,
) -> (usize, u32, VarBand16) {
    loop {
        let nlen = meta_len(entry.meta);
        if noff < nlen {
            return (nb, noff, entry);
        }
        noff -= nlen;
        nb += 1;
        entry = bands[nb];
    }
}

/// 32-byte aligned AoS band for `Move16` (2 bands per 64B cache line, 0 splits, 1 cache miss/16 B!).
#[repr(C, align(32))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Band32 {
    pub meta: u64,
    pub w0: u64,
    pub w1: u64,
    pub _pad: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Move16Aos {
    pub n: usize,
    pub bands: Vec<Band32>,
}

impl Move16Aos {
    pub fn from_move16(m: &Move16, out: &mut Move16Aos) {
        out.n = m.n;
        out.bands.clear();
        out.bands.reserve(m.nav.len());
        for (&meta, &w) in m.nav.iter().zip(m.words.iter()) {
            out.bands.push(Band32 {
                meta,
                w0: w[0],
                w1: w[1],
                _pad: 0,
            });
        }
    }

    pub fn persistent_bytes(&self) -> usize {
        self.bands.len() * std::mem::size_of::<Band32>()
    }

    pub fn compute_starts(&self, starts: &mut Vec<u32>) {
        starts.clear();
        starts.reserve(self.bands.len());
        let mut acc = 0u32;
        for b in &self.bands {
            starts.push(acc);
            acc += meta_len(b.meta);
        }
    }
}

#[cold]
#[inline(never)]
fn ff_cold_band32(
    bands: &[Band32],
    mut nb: usize,
    mut noff: u32,
    mut entry: Band32,
) -> (usize, u32, Band32) {
    loop {
        let nlen = meta_len(entry.meta);
        if noff < nlen {
            return (nb, noff, entry);
        }
        noff -= nlen;
        nb += 1;
        entry = bands[nb];
    }
}

/// Exact Nishimoto-Tabei d-balancing for `Move16` (`k = 16`, bijection `q^16`, `d >= 2`).
pub fn balance_move16(m: &mut Move16, d: usize, s: &mut MoveScratch) -> BalanceStats {
    assert!(d >= 2, "balance_move16 requires d >= 2");
    let initial_bands = m.nav.len();
    if initial_bands == 0 {
        return BalanceStats::default();
    }
    let threshold = 2 * d;
    let mut rounds = 0usize;
    let mut total_splits = 0usize;
    let mut bal_w16: Vec<[u64; 2]> = Vec::new();

    loop {
        let cur_m = m.nav.len();
        let mut round_splits = 0usize;
        s.bal_first_child.clear();
        s.bal_first_child.reserve(cur_m + 1);
        s.bal_len.clear();
        bal_w16.clear();
        s.bal_tmp_db.clear();
        s.bal_tmp_doff.clear();

        for j in 0..cur_m {
            s.bal_first_child.push(s.bal_len.len() as u32);
            let meta = m.nav[j];
            let w = m.words[j];
            let jlen = meta_len(meta);
            let db0 = meta_dest_band(meta);
            let doff0 = meta_dest_off(meta);

            let mut rem = jlen;
            let mut b = db0;
            let mut off = doff0;
            let mut spanned = 0usize;
            while rem > 0 {
                let blen = meta_len(m.nav[b]);
                let take = rem.min(blen - off);
                rem -= take;
                off = 0;
                b += 1;
                spanned += 1;
            }

            if spanned <= threshold {
                s.bal_len.push(jlen);
                bal_w16.push(w);
                s.bal_tmp_db.push(db0 as u32);
                s.bal_tmp_doff.push(doff0);
            } else {
                let mut rem = jlen;
                let mut b = db0;
                let mut off = doff0;
                let mut pieces = 0usize;
                while rem > 0 {
                    let piece_db = b;
                    let piece_doff = off;
                    let mut piece_len = 0u32;
                    let mut count = 0usize;
                    while rem > 0 && count < d {
                        let blen = meta_len(m.nav[b]);
                        let take = rem.min(blen - off);
                        piece_len += take;
                        rem -= take;
                        off = 0;
                        b += 1;
                        count += 1;
                    }
                    s.bal_len.push(piece_len);
                    bal_w16.push(w);
                    s.bal_tmp_db.push(piece_db as u32);
                    s.bal_tmp_doff.push(piece_doff);
                    pieces += 1;
                }
                round_splits += pieces - 1;
            }
        }
        s.bal_first_child.push(s.bal_len.len() as u32);

        if round_splits == 0 {
            break;
        }
        rounds += 1;
        total_splits += round_splits;

        let new_m = s.bal_len.len();
        m.nav.clear();
        m.words.clear();
        m.nav.reserve(new_m);
        m.words.reserve(new_m);
        for (e, &w16) in bal_w16.iter().enumerate().take(new_m) {
            let db = s.bal_tmp_db[e] as usize;
            let mut doff = s.bal_tmp_doff[e];
            let mut c = s.bal_first_child[db] as usize;
            loop {
                let clen = s.bal_len[c];
                if doff < clen {
                    break;
                }
                doff -= clen;
                c += 1;
            }
            m.nav.push(pack_meta(s.bal_len[e], doff, c as u32));
            m.words.push(w16);
        }
    }

    let mut max_covered_after = 0usize;
    for j in 0..m.nav.len() {
        let meta = m.nav[j];
        let mut rem = meta_len(meta);
        let mut b = meta_dest_band(meta);
        let mut off = meta_dest_off(meta);
        let mut spanned = 0usize;
        while rem > 0 {
            let blen = meta_len(m.nav[b]);
            let take = rem.min(blen - off);
            rem -= take;
            off = 0;
            b += 1;
            spanned += 1;
        }
        if spanned > max_covered_after {
            max_covered_after = spanned;
        }
    }
    debug_assert!(max_covered_after <= threshold);

    BalanceStats {
        initial_bands,
        final_bands: m.nav.len(),
        rounds,
        splits: total_splits,
        max_covered_after,
    }
}

/// Carry-forward 1-load/step, zero-memset, 64-step batched 4-lane walk for `MoveK` (`k = 8`).
pub fn walk_k8_4lane_fast(
    mk: &mut MoveK,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    debug_assert_eq!(mk.k, 8);
    let n = mk.n;
    const K: usize = 8;
    const L: usize = 4;
    if n < 4 * L * K {
        crate::move_table::walk_fixed_1lane(mk, m1, orig_ptr, out, s);
        return;
    }

    m1.compute_starts(&mut s.starts_m1);
    mk.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        K,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        crate::move_table::walk_fixed_1lane(mk, m1, orig_ptr, out, s);
        return;
    };
    if starts.len() != L {
        crate::move_table::walk_fixed_multilane::<4>(mk, m1, orig_ptr, out, s);
        return;
    }

    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(mk.bands[bi].meta) {
            mk.bands[bi].meta |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / L * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &mk.bands;
    let guards = &s.guards;

    // Preload initial 4 band entries into registers (carry-forward invariant: `e_i == bands[b_i]`).
    let mut b0 = starts[0].1;
    let mut off0 = starts[0].2;
    let mut e0 = bands[b0];
    let mut b1 = starts[1].1;
    let mut off1 = starts[1].2;
    let mut e1 = bands[b1];
    let mut b2 = starts[2].1;
    let mut off2 = starts[2].2;
    let mut e2 = bands[b2];
    let mut b3 = starts[3].1;
    let mut off3 = starts[3].2;
    let mut e3 = bands[b3];

    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    const BATCH: usize = 64;
    while active_count == L {
        grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * K);

        let (s0, rest) = s.lane_bufs.split_at_mut(1);
        let (s1, rest) = rest.split_at_mut(1);
        let (s2, rest) = rest.split_at_mut(1);
        let (s3, _) = rest.split_at_mut(1);
        let buf0 = &mut s0[0][..];
        let buf1 = &mut s1[0][..];
        let buf2 = &mut s2[0][..];
        let buf3 = &mut s3[0][..];
        let mut p0 = lane_pos[0];
        let mut p1 = lane_pos[1];
        let mut p2 = lane_pos[2];
        let mut p3 = lane_pos[3];

        for _ in 0..BATCH {
            // Emit all 4 words already resident in registers!
            p0 -= K;
            p1 -= K;
            p2 -= K;
            p3 -= K;
            buf0[p0..p0 + K].copy_from_slice(&e0.word.to_le_bytes());
            buf1[p1..p1 + K].copy_from_slice(&e1.word.to_le_bytes());
            buf2[p2..p2 + K].copy_from_slice(&e2.word.to_le_bytes());
            buf3[p3..p3 + K].copy_from_slice(&e3.word.to_le_bytes());

            let nb0 = meta_dest_band(e0.meta);
            let noff0 = meta_dest_off(e0.meta) + off0;
            let nb1 = meta_dest_band(e1.meta);
            let noff1 = meta_dest_off(e1.meta) + off1;
            let nb2 = meta_dest_band(e2.meta);
            let noff2 = meta_dest_off(e2.meta) + off2;
            let nb3 = meta_dest_band(e3.meta);
            let noff3 = meta_dest_off(e3.meta) + off3;

            // ONLY ONE 16-byte load per lane per step — 4 independent loads in flight simultaneously!
            let ne0 = bands[nb0];
            let ne1 = bands[nb1];
            let ne2 = bands[nb2];
            let ne3 = bands[nb3];

            let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                (nb0, noff0, ne0)
            } else {
                ff_cold_band16(bands, nb0, noff0, ne0)
            };
            let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                (nb1, noff1, ne1)
            } else {
                ff_cold_band16(bands, nb1, noff1, ne1)
            };
            let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                (nb2, noff2, ne2)
            } else {
                ff_cold_band16(bands, nb2, noff2, ne2)
            };
            let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                (nb3, noff3, ne3)
            } else {
                ff_cold_band16(bands, nb3, noff3, ne3)
            };

            b0 = fb0;
            off0 = fo0;
            e0 = fe0;
            b1 = fb1;
            off1 = fo1;
            e1 = fe1;
            b2 = fb2;
            off2 = fo2;
            e2 = fe2;
            b3 = fb3;
            off3 = fo3;
            e3 = fe3;

            if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                if meta_has_guard(e0.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                        p0 += rem as usize;
                        end_lane[0] = hl;
                        active[0] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e1.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                        p1 += rem as usize;
                        end_lane[1] = hl;
                        active[1] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e2.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                        p2 += rem as usize;
                        end_lane[2] = hl;
                        active[2] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e3.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                        p3 += rem as usize;
                        end_lane[3] = hl;
                        active[3] = false;
                        active_count -= 1;
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
        lane_pos[0] = p0;
        lane_pos[1] = p1;
        lane_pos[2] = p2;
        lane_pos[3] = p3;
    }

    let mut cur_b = [b0, b1, b2, b3];
    let mut cur_off = [off0, off1, off2, off3];
    let mut cur_e = [e0, e1, e2, e3];
    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + K].copy_from_slice(&e.word.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        mk.bands[bi].meta &= !GUARD_BIT;
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Carry-forward 1-load/step, zero-memset, 64-step batched 8-lane walk for `MoveK` (`k = 8`).
pub fn walk_k8_8lane_fast(
    mk: &mut MoveK,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    debug_assert_eq!(mk.k, 8);
    let n = mk.n;
    const K: usize = 8;
    const L: usize = 8;
    if n < 4 * L * K {
        crate::move_table::walk_fixed_1lane(mk, m1, orig_ptr, out, s);
        return;
    }

    m1.compute_starts(&mut s.starts_m1);
    mk.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        K,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        crate::move_table::walk_fixed_1lane(mk, m1, orig_ptr, out, s);
        return;
    };
    if starts.len() != L {
        crate::move_table::walk_fixed_multilane::<8>(mk, m1, orig_ptr, out, s);
        return;
    }

    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(mk.bands[bi].meta) {
            mk.bands[bi].meta |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / L * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &mk.bands;
    let guards = &s.guards;

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut cur_e = [Band16::default(); L];
    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    for m in 0..L {
        cur_b[m] = starts[m].1;
        cur_off[m] = starts[m].2;
        cur_e[m] = bands[cur_b[m]];
    }

    const BATCH: usize = 64;
    while active_count == L {
        for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
            grow_lane_slab(buf, pos, BATCH * K);
        }
        for _ in 0..BATCH {
            let mut nb = [0usize; L];
            let mut noff = [0u32; L];
            for m in 0..L {
                let lp = lane_pos[m] - K;
                lane_pos[m] = lp;
                s.lane_bufs[m][lp..lp + K].copy_from_slice(&cur_e[m].word.to_le_bytes());
                nb[m] = meta_dest_band(cur_e[m].meta);
                noff[m] = meta_dest_off(cur_e[m].meta) + cur_off[m];
            }
            // Issue 8 independent 16-byte loads in parallel!
            let ne = [
                bands[nb[0]],
                bands[nb[1]],
                bands[nb[2]],
                bands[nb[3]],
                bands[nb[4]],
                bands[nb[5]],
                bands[nb[6]],
                bands[nb[7]],
            ];
            let mut guard_or = 0u64;
            for m in 0..L {
                let (fb, fo, fe) = if noff[m] < meta_len(ne[m].meta) {
                    (nb[m], noff[m], ne[m])
                } else {
                    ff_cold_band16(bands, nb[m], noff[m], ne[m])
                };
                cur_b[m] = fb;
                cur_off[m] = fo;
                cur_e[m] = fe;
                guard_or |= fe.meta;
            }
            if (guard_or as i64) < 0 {
                for m in 0..L {
                    if meta_has_guard(cur_e[m].meta) {
                        if let Some((hl, rem)) = find_guard(guards, cur_b[m] as u32, cur_off[m]) {
                            lane_pos[m] += rem as usize;
                            end_lane[m] = hl;
                            active[m] = false;
                            active_count -= 1;
                        }
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
    }

    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + K].copy_from_slice(&e.word.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        mk.bands[bi].meta &= !GUARD_BIT;
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Carry-forward 1-cache-line/16B, zero-memset, 64-step batched 4-lane walk for `Move16Aos`.
pub fn walk_k16_4lane_fast(
    m16: &mut Move16Aos,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = m16.n;
    const K: usize = 16;
    const L: usize = 4;
    if n < 4 * L * K {
        // Fallback single-lane
        ensure_len_no_zero(out, n);
        out.truncate(n);
        if n == 0 {
            return;
        }
        m16.compute_starts(&mut s.starts_mk);
        let idx = s
            .starts_mk
            .partition_point(|&st| (st as usize) <= orig_ptr as usize)
            - 1;
        let mut b = idx;
        let mut off = (orig_ptr as usize - s.starts_mk[idx] as usize) as u32;
        let mut pos = n;
        for _ in 0..(n / K) {
            let e = m16.bands[b];
            pos -= K;
            out[pos..pos + 8].copy_from_slice(&e.w0.to_le_bytes());
            out[pos + 8..pos + 16].copy_from_slice(&e.w1.to_le_bytes());
            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + off;
            let ne = m16.bands[nb];
            let (fb, fo, _) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band32(&m16.bands, nb, noff, ne)
            };
            b = fb;
            off = fo;
        }
        if pos > 0 {
            let cur_row = s.starts_mk[b] as usize + off as usize;
            m1.compute_starts(&mut s.starts_m1);
            let (mut b1, mut off1) = m1.locate_row(cur_row, &s.starts_m1);
            while pos > 0 {
                let e1 = m1.bands[b1];
                pos -= 1;
                out[pos] = e1.word as u8;
                let (nb, noff, _, _) = m1.step_one(b1, off1);
                b1 = nb;
                off1 = noff;
            }
        }
        return;
    }

    m1.compute_starts(&mut s.starts_m1);
    m16.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        K,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        // Recursive small fallback
        let mut dummy = Move16Aos {
            n: 0,
            bands: Vec::new(),
        };
        std::mem::swap(&mut dummy, m16);
        // Single-lane
        ensure_len_no_zero(out, n);
        out.truncate(n);
        let idx = s
            .starts_mk
            .partition_point(|&st| (st as usize) <= orig_ptr as usize)
            - 1;
        let mut b = idx;
        let mut off = (orig_ptr as usize - s.starts_mk[idx] as usize) as u32;
        let mut pos = n;
        for _ in 0..(n / K) {
            let e = dummy.bands[b];
            pos -= K;
            out[pos..pos + 8].copy_from_slice(&e.w0.to_le_bytes());
            out[pos + 8..pos + 16].copy_from_slice(&e.w1.to_le_bytes());
            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + off;
            let ne = dummy.bands[nb];
            let (fb, fo, _) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band32(&dummy.bands, nb, noff, ne)
            };
            b = fb;
            off = fo;
        }
        if pos > 0 {
            let cur_row = s.starts_mk[b] as usize + off as usize;
            let (mut b1, mut off1) = m1.locate_row(cur_row, &s.starts_m1);
            while pos > 0 {
                let e1 = m1.bands[b1];
                pos -= 1;
                out[pos] = e1.word as u8;
                let (nb, noff, _, _) = m1.step_one(b1, off1);
                b1 = nb;
                off1 = noff;
            }
        }
        std::mem::swap(&mut dummy, m16);
        return;
    };

    let actual_l = starts.len();
    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(m16.bands[bi].meta) {
            m16.bands[bi].meta |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / actual_l * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < actual_l {
        s.lane_bufs.resize_with(actual_l, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s
        .lane_bufs
        .iter_mut()
        .zip(lane_pos.iter_mut())
        .take(actual_l)
    {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &m16.bands;
    let guards = &s.guards;

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut cur_e = [Band32::default(); L];
    let mut active = [false; L];
    let mut end_lane = [0u8; L];
    let mut active_count = actual_l;

    for m in 0..actual_l {
        cur_b[m] = starts[m].1;
        cur_off[m] = starts[m].2;
        cur_e[m] = bands[cur_b[m]];
        active[m] = true;
    }

    const BATCH: usize = 64;
    if active_count == L {
        let mut b0 = cur_b[0];
        let mut off0 = cur_off[0];
        let mut e0 = cur_e[0];
        let mut b1 = cur_b[1];
        let mut off1 = cur_off[1];
        let mut e1 = cur_e[1];
        let mut b2 = cur_b[2];
        let mut off2 = cur_off[2];
        let mut e2 = cur_e[2];
        let mut b3 = cur_b[3];
        let mut off3 = cur_off[3];
        let mut e3 = cur_e[3];

        while active_count == L {
            grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * K);
            grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * K);
            grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * K);
            grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * K);

            let (s0, rest) = s.lane_bufs.split_at_mut(1);
            let (s1, rest) = rest.split_at_mut(1);
            let (s2, rest) = rest.split_at_mut(1);
            let (s3, _) = rest.split_at_mut(1);
            let buf0 = &mut s0[0][..];
            let buf1 = &mut s1[0][..];
            let buf2 = &mut s2[0][..];
            let buf3 = &mut s3[0][..];
            let mut p0 = lane_pos[0];
            let mut p1 = lane_pos[1];
            let mut p2 = lane_pos[2];
            let mut p3 = lane_pos[3];

            for _ in 0..BATCH {
                p0 -= K;
                p1 -= K;
                p2 -= K;
                p3 -= K;
                buf0[p0..p0 + 8].copy_from_slice(&e0.w0.to_le_bytes());
                buf0[p0 + 8..p0 + 16].copy_from_slice(&e0.w1.to_le_bytes());
                buf1[p1..p1 + 8].copy_from_slice(&e1.w0.to_le_bytes());
                buf1[p1 + 8..p1 + 16].copy_from_slice(&e1.w1.to_le_bytes());
                buf2[p2..p2 + 8].copy_from_slice(&e2.w0.to_le_bytes());
                buf2[p2 + 8..p2 + 16].copy_from_slice(&e2.w1.to_le_bytes());
                buf3[p3..p3 + 8].copy_from_slice(&e3.w0.to_le_bytes());
                buf3[p3 + 8..p3 + 16].copy_from_slice(&e3.w1.to_le_bytes());

                let nb0 = meta_dest_band(e0.meta);
                let noff0 = meta_dest_off(e0.meta) + off0;
                let nb1 = meta_dest_band(e1.meta);
                let noff1 = meta_dest_off(e1.meta) + off1;
                let nb2 = meta_dest_band(e2.meta);
                let noff2 = meta_dest_off(e2.meta) + off2;
                let nb3 = meta_dest_band(e3.meta);
                let noff3 = meta_dest_off(e3.meta) + off3;

                // ONE single 32-byte load per lane per 16 bytes emitted!
                let ne0 = bands[nb0];
                let ne1 = bands[nb1];
                let ne2 = bands[nb2];
                let ne3 = bands[nb3];

                let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                    (nb0, noff0, ne0)
                } else {
                    ff_cold_band32(bands, nb0, noff0, ne0)
                };
                let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                    (nb1, noff1, ne1)
                } else {
                    ff_cold_band32(bands, nb1, noff1, ne1)
                };
                let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                    (nb2, noff2, ne2)
                } else {
                    ff_cold_band32(bands, nb2, noff2, ne2)
                };
                let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                    (nb3, noff3, ne3)
                } else {
                    ff_cold_band32(bands, nb3, noff3, ne3)
                };

                b0 = fb0;
                off0 = fo0;
                e0 = fe0;
                b1 = fb1;
                off1 = fo1;
                e1 = fe1;
                b2 = fb2;
                off2 = fo2;
                e2 = fe2;
                b3 = fb3;
                off3 = fo3;
                e3 = fe3;

                if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                    if meta_has_guard(e0.meta) {
                        if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                            p0 += rem as usize;
                            end_lane[0] = hl;
                            active[0] = false;
                            active_count -= 1;
                        }
                    }
                    if meta_has_guard(e1.meta) {
                        if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                            p1 += rem as usize;
                            end_lane[1] = hl;
                            active[1] = false;
                            active_count -= 1;
                        }
                    }
                    if meta_has_guard(e2.meta) {
                        if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                            p2 += rem as usize;
                            end_lane[2] = hl;
                            active[2] = false;
                            active_count -= 1;
                        }
                    }
                    if meta_has_guard(e3.meta) {
                        if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                            p3 += rem as usize;
                            end_lane[3] = hl;
                            active[3] = false;
                            active_count -= 1;
                        }
                    }
                    if active_count < L {
                        break;
                    }
                }
            }
            lane_pos[0] = p0;
            lane_pos[1] = p1;
            lane_pos[2] = p2;
            lane_pos[3] = p3;
        }
        cur_b = [b0, b1, b2, b3];
        cur_off = [off0, off1, off2, off3];
        cur_e = [e0, e1, e2, e3];
    }

    while active_count > 0 {
        for m in 0..actual_l {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + 8].copy_from_slice(&e.w0.to_le_bytes());
            s.lane_bufs[m][lp + 8..lp + 16].copy_from_slice(&e.w1.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band32(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        m16.bands[bi].meta &= !GUARD_BIT;
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Carry-forward 1-load/step, zero-memset, 64-step batched 4-lane walk for `VarMove` (`k_j in 1..=8`).
pub fn walk_vm_4lane_fast(
    vm: &mut VarMove,
    m1: &MoveK,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = vm.n;
    let k_max = vm.max_depth;
    const L: usize = 4;
    if n < 4 * L * k_max {
        walk_varmove_1lane(vm, m1, orig_ptr, out, s);
        return;
    }

    m1.compute_starts(&mut s.starts_m1);
    vm.compute_starts(&mut s.starts_mk);
    let Some(starts) = setup_guards(
        n,
        k_max,
        m1,
        &s.starts_m1,
        &s.starts_mk,
        orig_ptr,
        L,
        &mut s.guards,
    ) else {
        walk_varmove_1lane(vm, m1, orig_ptr, out, s);
        return;
    };
    if starts.len() != L {
        walk_varmove_multilane::<4>(vm, m1, orig_ptr, out, s);
        return;
    }

    s.marked_bands.clear();
    for g in &s.guards {
        let bi = g.band as usize;
        if !meta_has_guard(vm.bands[bi].meta) {
            vm.bands[bi].meta |= GUARD_BIT;
            s.marked_bands.push(bi);
        }
    }

    let init_slab = (n / L * 2 + 4096).min(n + 64) + 16;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &vm.bands;
    let guards = &s.guards;

    let mut b0 = starts[0].1;
    let mut off0 = starts[0].2;
    let mut e0 = bands[b0];
    let mut b1 = starts[1].1;
    let mut off1 = starts[1].2;
    let mut e1 = bands[b1];
    let mut b2 = starts[2].1;
    let mut off2 = starts[2].2;
    let mut e2 = bands[b2];
    let mut b3 = starts[3].1;
    let mut off3 = starts[3].2;
    let mut e3 = bands[b3];

    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    const BATCH: usize = 64;
    while active_count == L {
        grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * 8 + 8);

        let (s0, rest) = s.lane_bufs.split_at_mut(1);
        let (s1, rest) = rest.split_at_mut(1);
        let (s2, rest) = rest.split_at_mut(1);
        let (s3, _) = rest.split_at_mut(1);
        let buf0 = &mut s0[0][..];
        let buf1 = &mut s1[0][..];
        let buf2 = &mut s2[0][..];
        let buf3 = &mut s3[0][..];
        let mut p0 = lane_pos[0];
        let mut p1 = lane_pos[1];
        let mut p2 = lane_pos[2];
        let mut p3 = lane_pos[3];

        for _ in 0..BATCH {
            let k0 = meta_depth(e0.meta);
            let k1 = meta_depth(e1.meta);
            let k2 = meta_depth(e2.meta);
            let k3 = meta_depth(e3.meta);

            buf0[p0 - 8..p0].copy_from_slice(&e0.word_hi.to_le_bytes());
            buf1[p1 - 8..p1].copy_from_slice(&e1.word_hi.to_le_bytes());
            buf2[p2 - 8..p2].copy_from_slice(&e2.word_hi.to_le_bytes());
            buf3[p3 - 8..p3].copy_from_slice(&e3.word_hi.to_le_bytes());
            p0 -= k0;
            p1 -= k1;
            p2 -= k2;
            p3 -= k3;

            let nb0 = meta_dest_band(e0.meta);
            let noff0 = meta_dest_off(e0.meta) + off0;
            let nb1 = meta_dest_band(e1.meta);
            let noff1 = meta_dest_off(e1.meta) + off1;
            let nb2 = meta_dest_band(e2.meta);
            let noff2 = meta_dest_off(e2.meta) + off2;
            let nb3 = meta_dest_band(e3.meta);
            let noff3 = meta_dest_off(e3.meta) + off3;

            let ne0 = bands[nb0];
            let ne1 = bands[nb1];
            let ne2 = bands[nb2];
            let ne3 = bands[nb3];

            let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                (nb0, noff0, ne0)
            } else {
                ff_cold_var16(bands, nb0, noff0, ne0)
            };
            let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                (nb1, noff1, ne1)
            } else {
                ff_cold_var16(bands, nb1, noff1, ne1)
            };
            let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                (nb2, noff2, ne2)
            } else {
                ff_cold_var16(bands, nb2, noff2, ne2)
            };
            let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                (nb3, noff3, ne3)
            } else {
                ff_cold_var16(bands, nb3, noff3, ne3)
            };

            b0 = fb0;
            off0 = fo0;
            e0 = fe0;
            b1 = fb1;
            off1 = fo1;
            e1 = fe1;
            b2 = fb2;
            off2 = fo2;
            e2 = fe2;
            b3 = fb3;
            off3 = fo3;
            e3 = fe3;

            if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                if meta_has_guard(e0.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                        if (rem as usize) < k0 {
                            p0 += rem as usize;
                            end_lane[0] = hl;
                            active[0] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e1.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                        if (rem as usize) < k1 {
                            p1 += rem as usize;
                            end_lane[1] = hl;
                            active[1] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e2.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                        if (rem as usize) < k2 {
                            p2 += rem as usize;
                            end_lane[2] = hl;
                            active[2] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e3.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                        if (rem as usize) < k3 {
                            p3 += rem as usize;
                            end_lane[3] = hl;
                            active[3] = false;
                            active_count -= 1;
                        }
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
        lane_pos[0] = p0;
        lane_pos[1] = p1;
        lane_pos[2] = p2;
        lane_pos[3] = p3;
    }

    let mut cur_b = [b0, b1, b2, b3];
    let mut cur_off = [off0, off1, off2, off3];
    let mut cur_e = [e0, e1, e2, e3];
    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            let e = cur_e[m];
            let step_k = meta_depth(e.meta);
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], 16);
            let lp = lane_pos[m];
            s.lane_bufs[m][lp - 8..lp].copy_from_slice(&e.word_hi.to_le_bytes());
            lane_pos[m] = lp - step_k;

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_var16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    if (rem as usize) < step_k {
                        lane_pos[m] += rem as usize;
                        end_lane[m] = hl;
                        active[m] = false;
                        active_count -= 1;
                    }
                }
            }
        }
    }

    for &bi in &s.marked_bands {
        vm.bands[bi].meta &= !GUARD_BIT;
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Precomputed multi-lane start & guard metadata (<= 1.5 KiB/block) so prebuilt consumer
/// timings measure pure walk + stitch without re-scanning all bands via `compute_starts`.
#[derive(Clone, Debug, Default)]
pub struct PrebuiltPlan {
    pub starts: Vec<(usize, usize, u32)>,
    pub guards: Vec<crate::move_table::GuardEntry>,
}

impl PrebuiltPlan {
    pub fn metadata_bytes(&self) -> usize {
        self.starts.len() * std::mem::size_of::<(usize, usize, u32)>()
            + self.guards.len() * std::mem::size_of::<crate::move_table::GuardEntry>()
    }

    pub fn build_for_movek(
        mk: &mut MoveK,
        m1: &MoveK,
        orig_ptr: u32,
        lanes: usize,
        s: &mut MoveScratch,
    ) -> Option<Self> {
        if mk.n < 4 * lanes * mk.k {
            return None;
        }
        m1.compute_starts(&mut s.starts_m1);
        mk.compute_starts(&mut s.starts_mk);
        let mut guards = Vec::new();
        let starts = setup_guards(
            mk.n,
            mk.k,
            m1,
            &s.starts_m1,
            &s.starts_mk,
            orig_ptr,
            lanes,
            &mut guards,
        )?;
        if starts.len() != lanes {
            return None;
        }
        for g in &guards {
            mk.bands[g.band as usize].meta |= GUARD_BIT;
        }
        Some(PrebuiltPlan { starts, guards })
    }

    pub fn build_for_move16(
        m16: &mut Move16Aos,
        m1: &MoveK,
        orig_ptr: u32,
        lanes: usize,
        s: &mut MoveScratch,
    ) -> Option<Self> {
        if m16.n < 4 * lanes * 16 {
            return None;
        }
        m1.compute_starts(&mut s.starts_m1);
        m16.compute_starts(&mut s.starts_mk);
        let mut guards = Vec::new();
        let starts = setup_guards(
            m16.n,
            16,
            m1,
            &s.starts_m1,
            &s.starts_mk,
            orig_ptr,
            lanes,
            &mut guards,
        )?;
        if starts.len() != lanes {
            return None;
        }
        for g in &guards {
            m16.bands[g.band as usize].meta |= GUARD_BIT;
        }
        Some(PrebuiltPlan { starts, guards })
    }

    pub fn build_for_varmove(
        vm: &mut VarMove,
        m1: &MoveK,
        orig_ptr: u32,
        lanes: usize,
        s: &mut MoveScratch,
    ) -> Option<Self> {
        if vm.n < 4 * lanes * vm.max_depth {
            return None;
        }
        m1.compute_starts(&mut s.starts_m1);
        vm.compute_starts(&mut s.starts_mk);
        let mut guards = Vec::new();
        let starts = setup_guards(
            vm.n,
            vm.max_depth,
            m1,
            &s.starts_m1,
            &s.starts_mk,
            orig_ptr,
            lanes,
            &mut guards,
        )?;
        if starts.len() != lanes {
            return None;
        }
        for g in &guards {
            vm.bands[g.band as usize].meta |= GUARD_BIT;
        }
        Some(PrebuiltPlan { starts, guards })
    }
}

/// Pure prebuilt 4-lane carry-forward walk for `MoveK` (`k = 8`): zero `compute_starts`, zero `memset`.
pub fn walk_k8_4lane_prebuilt(
    mk: &MoveK,
    plan: &PrebuiltPlan,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = mk.n;
    const K: usize = 8;
    const L: usize = 4;

    let init_slab = (n / L * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &mk.bands;
    let guards = &plan.guards;

    let mut b0 = plan.starts[0].1;
    let mut off0 = plan.starts[0].2;
    let mut e0 = bands[b0];
    let mut b1 = plan.starts[1].1;
    let mut off1 = plan.starts[1].2;
    let mut e1 = bands[b1];
    let mut b2 = plan.starts[2].1;
    let mut off2 = plan.starts[2].2;
    let mut e2 = bands[b2];
    let mut b3 = plan.starts[3].1;
    let mut off3 = plan.starts[3].2;
    let mut e3 = bands[b3];

    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    const BATCH: usize = 64;
    while active_count == L {
        grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * K);

        let (s0, rest) = s.lane_bufs.split_at_mut(1);
        let (s1, rest) = rest.split_at_mut(1);
        let (s2, rest) = rest.split_at_mut(1);
        let (s3, _) = rest.split_at_mut(1);
        let buf0 = &mut s0[0][..];
        let buf1 = &mut s1[0][..];
        let buf2 = &mut s2[0][..];
        let buf3 = &mut s3[0][..];
        let mut p0 = lane_pos[0];
        let mut p1 = lane_pos[1];
        let mut p2 = lane_pos[2];
        let mut p3 = lane_pos[3];

        for _ in 0..BATCH {
            p0 -= K;
            p1 -= K;
            p2 -= K;
            p3 -= K;
            buf0[p0..p0 + K].copy_from_slice(&e0.word.to_le_bytes());
            buf1[p1..p1 + K].copy_from_slice(&e1.word.to_le_bytes());
            buf2[p2..p2 + K].copy_from_slice(&e2.word.to_le_bytes());
            buf3[p3..p3 + K].copy_from_slice(&e3.word.to_le_bytes());

            let nb0 = meta_dest_band(e0.meta);
            let noff0 = meta_dest_off(e0.meta) + off0;
            let nb1 = meta_dest_band(e1.meta);
            let noff1 = meta_dest_off(e1.meta) + off1;
            let nb2 = meta_dest_band(e2.meta);
            let noff2 = meta_dest_off(e2.meta) + off2;
            let nb3 = meta_dest_band(e3.meta);
            let noff3 = meta_dest_off(e3.meta) + off3;

            let ne0 = bands[nb0];
            let ne1 = bands[nb1];
            let ne2 = bands[nb2];
            let ne3 = bands[nb3];

            let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                (nb0, noff0, ne0)
            } else {
                ff_cold_band16(bands, nb0, noff0, ne0)
            };
            let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                (nb1, noff1, ne1)
            } else {
                ff_cold_band16(bands, nb1, noff1, ne1)
            };
            let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                (nb2, noff2, ne2)
            } else {
                ff_cold_band16(bands, nb2, noff2, ne2)
            };
            let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                (nb3, noff3, ne3)
            } else {
                ff_cold_band16(bands, nb3, noff3, ne3)
            };

            b0 = fb0;
            off0 = fo0;
            e0 = fe0;
            b1 = fb1;
            off1 = fo1;
            e1 = fe1;
            b2 = fb2;
            off2 = fo2;
            e2 = fe2;
            b3 = fb3;
            off3 = fo3;
            e3 = fe3;

            if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                if meta_has_guard(e0.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                        p0 += rem as usize;
                        end_lane[0] = hl;
                        active[0] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e1.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                        p1 += rem as usize;
                        end_lane[1] = hl;
                        active[1] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e2.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                        p2 += rem as usize;
                        end_lane[2] = hl;
                        active[2] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e3.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                        p3 += rem as usize;
                        end_lane[3] = hl;
                        active[3] = false;
                        active_count -= 1;
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
        lane_pos[0] = p0;
        lane_pos[1] = p1;
        lane_pos[2] = p2;
        lane_pos[3] = p3;
    }

    let mut cur_b = [b0, b1, b2, b3];
    let mut cur_off = [off0, off1, off2, off3];
    let mut cur_e = [e0, e1, e2, e3];
    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + K].copy_from_slice(&e.word.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Pure prebuilt 8-lane carry-forward walk for `MoveK` (`k = 8`): zero `compute_starts`, zero `memset`.
pub fn walk_k8_8lane_prebuilt(
    mk: &MoveK,
    plan: &PrebuiltPlan,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = mk.n;
    const K: usize = 8;
    const L: usize = 8;

    let init_slab = (n / L * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &mk.bands;
    let guards = &plan.guards;

    let mut cur_b = [0usize; L];
    let mut cur_off = [0u32; L];
    let mut cur_e = [Band16::default(); L];
    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    for m in 0..L {
        cur_b[m] = plan.starts[m].1;
        cur_off[m] = plan.starts[m].2;
        cur_e[m] = bands[cur_b[m]];
    }

    const BATCH: usize = 64;
    while active_count == L {
        for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
            grow_lane_slab(buf, pos, BATCH * K);
        }
        for _ in 0..BATCH {
            let mut nb = [0usize; L];
            let mut noff = [0u32; L];
            for m in 0..L {
                let lp = lane_pos[m] - K;
                lane_pos[m] = lp;
                s.lane_bufs[m][lp..lp + K].copy_from_slice(&cur_e[m].word.to_le_bytes());
                nb[m] = meta_dest_band(cur_e[m].meta);
                noff[m] = meta_dest_off(cur_e[m].meta) + cur_off[m];
            }
            let ne = [
                bands[nb[0]],
                bands[nb[1]],
                bands[nb[2]],
                bands[nb[3]],
                bands[nb[4]],
                bands[nb[5]],
                bands[nb[6]],
                bands[nb[7]],
            ];
            let mut guard_or = 0u64;
            for m in 0..L {
                let (fb, fo, fe) = if noff[m] < meta_len(ne[m].meta) {
                    (nb[m], noff[m], ne[m])
                } else {
                    ff_cold_band16(bands, nb[m], noff[m], ne[m])
                };
                cur_b[m] = fb;
                cur_off[m] = fo;
                cur_e[m] = fe;
                guard_or |= fe.meta;
            }
            if (guard_or as i64) < 0 {
                for m in 0..L {
                    if meta_has_guard(cur_e[m].meta) {
                        if let Some((hl, rem)) = find_guard(guards, cur_b[m] as u32, cur_off[m]) {
                            lane_pos[m] += rem as usize;
                            end_lane[m] = hl;
                            active[m] = false;
                            active_count -= 1;
                        }
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
    }

    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + K].copy_from_slice(&e.word.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Pure prebuilt 4-lane carry-forward walk for `Move16Aos` (`k = 16`): zero `compute_starts`, zero `memset`.
pub fn walk_k16_4lane_prebuilt(
    m16: &Move16Aos,
    plan: &PrebuiltPlan,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = m16.n;
    const K: usize = 16;
    const L: usize = 4;

    let init_slab = (n / L * 2 + 4096).min(n + 64) + K;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &m16.bands;
    let guards = &plan.guards;

    let mut b0 = plan.starts[0].1;
    let mut off0 = plan.starts[0].2;
    let mut e0 = bands[b0];
    let mut b1 = plan.starts[1].1;
    let mut off1 = plan.starts[1].2;
    let mut e1 = bands[b1];
    let mut b2 = plan.starts[2].1;
    let mut off2 = plan.starts[2].2;
    let mut e2 = bands[b2];
    let mut b3 = plan.starts[3].1;
    let mut off3 = plan.starts[3].2;
    let mut e3 = bands[b3];

    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    const BATCH: usize = 64;
    while active_count == L {
        grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * K);
        grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * K);

        let (s0, rest) = s.lane_bufs.split_at_mut(1);
        let (s1, rest) = rest.split_at_mut(1);
        let (s2, rest) = rest.split_at_mut(1);
        let (s3, _) = rest.split_at_mut(1);
        let buf0 = &mut s0[0][..];
        let buf1 = &mut s1[0][..];
        let buf2 = &mut s2[0][..];
        let buf3 = &mut s3[0][..];
        let mut p0 = lane_pos[0];
        let mut p1 = lane_pos[1];
        let mut p2 = lane_pos[2];
        let mut p3 = lane_pos[3];

        for _ in 0..BATCH {
            p0 -= K;
            p1 -= K;
            p2 -= K;
            p3 -= K;
            buf0[p0..p0 + 8].copy_from_slice(&e0.w0.to_le_bytes());
            buf0[p0 + 8..p0 + 16].copy_from_slice(&e0.w1.to_le_bytes());
            buf1[p1..p1 + 8].copy_from_slice(&e1.w0.to_le_bytes());
            buf1[p1 + 8..p1 + 16].copy_from_slice(&e1.w1.to_le_bytes());
            buf2[p2..p2 + 8].copy_from_slice(&e2.w0.to_le_bytes());
            buf2[p2 + 8..p2 + 16].copy_from_slice(&e2.w1.to_le_bytes());
            buf3[p3..p3 + 8].copy_from_slice(&e3.w0.to_le_bytes());
            buf3[p3 + 8..p3 + 16].copy_from_slice(&e3.w1.to_le_bytes());

            let nb0 = meta_dest_band(e0.meta);
            let noff0 = meta_dest_off(e0.meta) + off0;
            let nb1 = meta_dest_band(e1.meta);
            let noff1 = meta_dest_off(e1.meta) + off1;
            let nb2 = meta_dest_band(e2.meta);
            let noff2 = meta_dest_off(e2.meta) + off2;
            let nb3 = meta_dest_band(e3.meta);
            let noff3 = meta_dest_off(e3.meta) + off3;

            let ne0 = bands[nb0];
            let ne1 = bands[nb1];
            let ne2 = bands[nb2];
            let ne3 = bands[nb3];

            let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                (nb0, noff0, ne0)
            } else {
                ff_cold_band32(bands, nb0, noff0, ne0)
            };
            let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                (nb1, noff1, ne1)
            } else {
                ff_cold_band32(bands, nb1, noff1, ne1)
            };
            let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                (nb2, noff2, ne2)
            } else {
                ff_cold_band32(bands, nb2, noff2, ne2)
            };
            let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                (nb3, noff3, ne3)
            } else {
                ff_cold_band32(bands, nb3, noff3, ne3)
            };

            b0 = fb0;
            off0 = fo0;
            e0 = fe0;
            b1 = fb1;
            off1 = fo1;
            e1 = fe1;
            b2 = fb2;
            off2 = fo2;
            e2 = fe2;
            b3 = fb3;
            off3 = fo3;
            e3 = fe3;

            if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                if meta_has_guard(e0.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                        p0 += rem as usize;
                        end_lane[0] = hl;
                        active[0] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e1.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                        p1 += rem as usize;
                        end_lane[1] = hl;
                        active[1] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e2.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                        p2 += rem as usize;
                        end_lane[2] = hl;
                        active[2] = false;
                        active_count -= 1;
                    }
                }
                if meta_has_guard(e3.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                        p3 += rem as usize;
                        end_lane[3] = hl;
                        active[3] = false;
                        active_count -= 1;
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
        lane_pos[0] = p0;
        lane_pos[1] = p1;
        lane_pos[2] = p2;
        lane_pos[3] = p3;
    }

    let mut cur_b = [b0, b1, b2, b3];
    let mut cur_off = [off0, off1, off2, off3];
    let mut cur_e = [e0, e1, e2, e3];
    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], K);
            let e = cur_e[m];
            let lp = lane_pos[m] - K;
            lane_pos[m] = lp;
            s.lane_bufs[m][lp..lp + 8].copy_from_slice(&e.w0.to_le_bytes());
            s.lane_bufs[m][lp + 8..lp + 16].copy_from_slice(&e.w1.to_le_bytes());

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_band32(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    lane_pos[m] += rem as usize;
                    end_lane[m] = hl;
                    active[m] = false;
                    active_count -= 1;
                }
            }
        }
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}

/// Pure prebuilt 4-lane carry-forward walk for `VarMove`: zero `compute_starts`, zero `memset`.
pub fn walk_vm_4lane_prebuilt(
    vm: &VarMove,
    plan: &PrebuiltPlan,
    out: &mut Vec<u8>,
    s: &mut MoveScratch,
) {
    let n = vm.n;
    const L: usize = 4;

    let init_slab = (n / L * 2 + 4096).min(n + 64) + 16;
    if s.lane_bufs.len() < L {
        s.lane_bufs.resize_with(L, Vec::new);
    }
    let mut lane_pos = [0usize; L];
    for (buf, pos) in s.lane_bufs.iter_mut().zip(lane_pos.iter_mut()).take(L) {
        ensure_len_no_zero(buf, init_slab);
        *pos = buf.len();
    }

    let bands = &vm.bands;
    let guards = &plan.guards;

    let mut b0 = plan.starts[0].1;
    let mut off0 = plan.starts[0].2;
    let mut e0 = bands[b0];
    let mut b1 = plan.starts[1].1;
    let mut off1 = plan.starts[1].2;
    let mut e1 = bands[b1];
    let mut b2 = plan.starts[2].1;
    let mut off2 = plan.starts[2].2;
    let mut e2 = bands[b2];
    let mut b3 = plan.starts[3].1;
    let mut off3 = plan.starts[3].2;
    let mut e3 = bands[b3];

    let mut active = [true; L];
    let mut end_lane = [0u8; L];
    let mut active_count = L;

    const BATCH: usize = 64;
    while active_count == L {
        grow_lane_slab(&mut s.lane_bufs[0], &mut lane_pos[0], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[1], &mut lane_pos[1], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[2], &mut lane_pos[2], BATCH * 8 + 8);
        grow_lane_slab(&mut s.lane_bufs[3], &mut lane_pos[3], BATCH * 8 + 8);

        let (s0, rest) = s.lane_bufs.split_at_mut(1);
        let (s1, rest) = rest.split_at_mut(1);
        let (s2, rest) = rest.split_at_mut(1);
        let (s3, _) = rest.split_at_mut(1);
        let buf0 = &mut s0[0][..];
        let buf1 = &mut s1[0][..];
        let buf2 = &mut s2[0][..];
        let buf3 = &mut s3[0][..];
        let mut p0 = lane_pos[0];
        let mut p1 = lane_pos[1];
        let mut p2 = lane_pos[2];
        let mut p3 = lane_pos[3];

        for _ in 0..BATCH {
            let k0 = meta_depth(e0.meta);
            let k1 = meta_depth(e1.meta);
            let k2 = meta_depth(e2.meta);
            let k3 = meta_depth(e3.meta);

            buf0[p0 - 8..p0].copy_from_slice(&e0.word_hi.to_le_bytes());
            buf1[p1 - 8..p1].copy_from_slice(&e1.word_hi.to_le_bytes());
            buf2[p2 - 8..p2].copy_from_slice(&e2.word_hi.to_le_bytes());
            buf3[p3 - 8..p3].copy_from_slice(&e3.word_hi.to_le_bytes());
            p0 -= k0;
            p1 -= k1;
            p2 -= k2;
            p3 -= k3;

            let nb0 = meta_dest_band(e0.meta);
            let noff0 = meta_dest_off(e0.meta) + off0;
            let nb1 = meta_dest_band(e1.meta);
            let noff1 = meta_dest_off(e1.meta) + off1;
            let nb2 = meta_dest_band(e2.meta);
            let noff2 = meta_dest_off(e2.meta) + off2;
            let nb3 = meta_dest_band(e3.meta);
            let noff3 = meta_dest_off(e3.meta) + off3;

            let ne0 = bands[nb0];
            let ne1 = bands[nb1];
            let ne2 = bands[nb2];
            let ne3 = bands[nb3];

            let (fb0, fo0, fe0) = if noff0 < meta_len(ne0.meta) {
                (nb0, noff0, ne0)
            } else {
                ff_cold_var16(bands, nb0, noff0, ne0)
            };
            let (fb1, fo1, fe1) = if noff1 < meta_len(ne1.meta) {
                (nb1, noff1, ne1)
            } else {
                ff_cold_var16(bands, nb1, noff1, ne1)
            };
            let (fb2, fo2, fe2) = if noff2 < meta_len(ne2.meta) {
                (nb2, noff2, ne2)
            } else {
                ff_cold_var16(bands, nb2, noff2, ne2)
            };
            let (fb3, fo3, fe3) = if noff3 < meta_len(ne3.meta) {
                (nb3, noff3, ne3)
            } else {
                ff_cold_var16(bands, nb3, noff3, ne3)
            };

            b0 = fb0;
            off0 = fo0;
            e0 = fe0;
            b1 = fb1;
            off1 = fo1;
            e1 = fe1;
            b2 = fb2;
            off2 = fo2;
            e2 = fe2;
            b3 = fb3;
            off3 = fo3;
            e3 = fe3;

            if ((e0.meta | e1.meta | e2.meta | e3.meta) as i64) < 0 {
                if meta_has_guard(e0.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b0 as u32, off0) {
                        if (rem as usize) < k0 {
                            p0 += rem as usize;
                            end_lane[0] = hl;
                            active[0] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e1.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b1 as u32, off1) {
                        if (rem as usize) < k1 {
                            p1 += rem as usize;
                            end_lane[1] = hl;
                            active[1] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e2.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b2 as u32, off2) {
                        if (rem as usize) < k2 {
                            p2 += rem as usize;
                            end_lane[2] = hl;
                            active[2] = false;
                            active_count -= 1;
                        }
                    }
                }
                if meta_has_guard(e3.meta) {
                    if let Some((hl, rem)) = find_guard(guards, b3 as u32, off3) {
                        if (rem as usize) < k3 {
                            p3 += rem as usize;
                            end_lane[3] = hl;
                            active[3] = false;
                            active_count -= 1;
                        }
                    }
                }
                if active_count < L {
                    break;
                }
            }
        }
        lane_pos[0] = p0;
        lane_pos[1] = p1;
        lane_pos[2] = p2;
        lane_pos[3] = p3;
    }

    let mut cur_b = [b0, b1, b2, b3];
    let mut cur_off = [off0, off1, off2, off3];
    let mut cur_e = [e0, e1, e2, e3];
    while active_count > 0 {
        for m in 0..L {
            if !active[m] {
                continue;
            }
            let e = cur_e[m];
            let step_k = meta_depth(e.meta);
            grow_lane_slab(&mut s.lane_bufs[m], &mut lane_pos[m], 16);
            let lp = lane_pos[m];
            s.lane_bufs[m][lp - 8..lp].copy_from_slice(&e.word_hi.to_le_bytes());
            lane_pos[m] = lp - step_k;

            let nb = meta_dest_band(e.meta);
            let noff = meta_dest_off(e.meta) + cur_off[m];
            let ne = bands[nb];
            let (fb, fo, fe) = if noff < meta_len(ne.meta) {
                (nb, noff, ne)
            } else {
                ff_cold_var16(bands, nb, noff, ne)
            };
            cur_b[m] = fb;
            cur_off[m] = fo;
            cur_e[m] = fe;
            if meta_has_guard(fe.meta) {
                if let Some((hl, rem)) = find_guard(guards, fb as u32, fo) {
                    if (rem as usize) < step_k {
                        lane_pos[m] += rem as usize;
                        end_lane[m] = hl;
                        active[m] = false;
                        active_count -= 1;
                    }
                }
            }
        }
    }

    ensure_len_no_zero(out, n);
    out.truncate(n);
    let mut pos = n;
    let mut lane = 0usize;
    let mut visited = [false; L];
    let mut emitted = 0usize;
    while !visited[lane] && pos > 0 {
        visited[lane] = true;
        let slice = &s.lane_bufs[lane][lane_pos[lane]..];
        let take = slice.len().min(pos);
        pos -= take;
        out[pos..pos + take].copy_from_slice(&slice[slice.len() - take..]);
        emitted += take;
        lane = end_lane[lane] as usize;
    }
    if emitted < n {
        repeat_cycle_suffix(out, emitted);
    }
}
