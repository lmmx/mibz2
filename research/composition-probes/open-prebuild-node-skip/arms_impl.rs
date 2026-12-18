// Staged candidate implementations for open-prebuild-node-skip (research only; never production).
// Compiled into staged copies of c85b6d2c under cfg(arm_H), cfg(arm_R1), cfg(arm_R1H), cfg(arm_R2H).

#[cfg(any(arm_R1, arm_R1H, arm_R2H, arm_R1G))]
#[derive(Default)]
pub(super) struct PruneScratch {
    /// (ret_b, w, ret_a) for excised E0 = R cap B literal intervals, sorted by ret_b
    e0_spans: Vec<(u32, u32, u32)>,
    /// (core_a_start, shift = ret_a - core_a_start) monotonic shift table for assign_bottom/hole_release
    exit_shifts: Vec<(u32, u32)>,
    /// Compact B-order event stream for R1H: bit 31 = 0 -> strip idx, bit 31 = 1 -> D\I gap width
    b_events: Vec<u32>,
    /// R2H reusable per-strip and event scratch
    dom_has_dci: Vec<u8>,
    img_has_dci: Vec<u8>,
    dom_ret_b: Vec<u32>,
    img_ret_a: Vec<u32>,
    /// (ret_b, w, ret_a, strip_byte) for isolated 1-step strips, sorted by ret_b
    iso_spans: Vec<(u32, u32, u32, u8)>,
    /// R2H compact piece stream: (kind_and_idx, w, ret)
    /// For A-side: (id_or_gap, ...)
    a_pieces: Vec<(u32, u32, u32)>,
    b_pieces: Vec<(u32, u32, u32)>,
    /// R2H terminals[1] list in ret_a order: (node_id_in_1_to_x, w, ret_a)
    t1_list: Vec<(u32, u32, u32)>,
    /// R2H B-suffix strip/gap events: (is_gap_bit | id_or_w, ...)
    b_suf: Vec<u32>,
}

#[cfg(any(arm_H, arm_R1H, arm_R2H))]
type GNode = [u32; 4];

#[cfg(any(arm_H, arm_R1H, arm_R2H))]
#[inline(always)]
fn gpair(a: &mut [GNode], g: usize, b: usize) {
    a[g][1] = (a[g][1] & 0xffff_0000) | b as u32;
    a[b][1] = (a[b][1] & 0x0000_ffff) | ((g as u32) << 16);
}

#[cfg(any(arm_H, arm_R1H, arm_R2H))]
#[inline(never)]
fn hole_reduce(
    a: &mut [GNode],
    mut x: usize,
    mut y: usize,
    mut h: usize,
    mut left: u32,
    tape: &mut FlatSlice,
    steps: &mut usize,
) -> Option<(usize, usize, usize)> {
    let mut taken = 0usize;
    while left != 0 {
        let wx = a[x][2];
        let wy = a[y][2];
        let z = wx.min(wy);
        assert!(z > 0 && z <= left);
        left -= z;
        taken += 1;
        let v = (a[y][1] >> 16) as usize;
        let c = if wx < wy { x } else { y };
        a[h][0] = c as u32;
        if x != y {
            let w = tape.put(a[x][3], a[y][3]);
            if tape.failed {
                return None;
            }
            a[c][3] = w;
        }
        if wx < wy {
            a[y][2] = wy - wx;
            h = x;
            x = a[x][0] as usize;
        } else if wy < wx {
            a[x][2] = wx - wy;
            h = v;
            y = a[v][0] as usize;
        } else {
            let p = a[x][0] as usize;
            let q = a[v][0] as usize;
            let u = (a[x][1] & 0xffff) as usize;
            gpair(a, v, u);
            if x != y {
                let b = (a[x][1] >> 16) as usize;
                gpair(a, b, y);
            }
            h = if x == v { 0 } else { v };
            x = p;
            y = q;
        }
    }
    *steps = taken;
    Some((x, y, h))
}

#[cfg(arm_H)]
fn hole_release_plain(a: &mut [GNode], x: usize, mut y: usize, h: usize, mut sum: u32) -> usize {
    let mut next = h;
    while y != 0 {
        let g = (a[y][1] >> 16) as usize;
        let w = a[y][2];
        assert!(w > 0 && w <= sum);
        sum -= w;
        a[y][1] = sum;
        a[y][0] |= (next as u32) << 16;
        if g == h {
            y = x;
            next = 0;
        } else {
            y = (a[g][0] & 0xffff) as usize;
            next = g;
        }
    }
    assert_eq!(sum, 0);
    next
}

#[cfg(any(arm_R1H, arm_R2H))]
fn hole_release_shifted(
    a: &mut [GNode],
    x: usize,
    mut y: usize,
    h: usize,
    mut sum: u32,
    exit_shifts: &[(u32, u32)],
) -> usize {
    let mut next = h;
    let mut ei = exit_shifts.len();
    while y != 0 {
        let g = (a[y][1] >> 16) as usize;
        let w = a[y][2];
        assert!(w > 0 && w <= sum);
        sum -= w;
        while ei > 1 && sum < exit_shifts[ei - 1].0 {
            ei -= 1;
        }
        a[y][1] = sum + exit_shifts[ei - 1].1;
        a[y][0] |= (next as u32) << 16;
        if g == h {
            y = x;
            next = 0;
        } else {
            y = (a[g][0] & 0xffff) as usize;
            next = g;
        }
    }
    assert_eq!(sum, 0);
    next
}

#[inline(always)]
fn update_ret_start(
    rle_meta: &mut super::super::interval_rle::RleMeta,
    fb: &mut usize,
    cum_ret: &mut u32,
    lo: u32,
    hi: u32,
) {
    while *fb < 256 && rle_meta.first[*fb] <= lo {
        rle_meta.ret_start[*fb] = *cum_ret;
        *fb += 1;
    }
    while *fb < 256 && rle_meta.first[*fb] < hi {
        rle_meta.ret_start[*fb] = *cum_ret + (rle_meta.first[*fb] - lo);
        *fb += 1;
    }
    *cum_ret += hi - lo;
}

/// Shared non-literal band sealing helper (word length > 0 or general).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn seal_word_band(
    a: usize,
    dst: u32,
    width: u32,
    node_word: u32,
    tape: &FlatSlice<'_>,
    collect_meta: bool,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    long_table: &mut [u32],
    rle_meta: &mut super::super::interval_rle::RleMeta,
) -> u32 {
    const LONG_TABLE: usize = 1024;
    let (p, wlen) = tape.get(node_word);
    if collect_meta {
        rle_meta.raw_mass += (width as usize) * (wlen + 1);
    }
    if wlen == 0 {
        a as u32
    } else if wlen < INLINE {
        let mut arr = tape.short_array(p);
        arr[wlen] = a as u8;
        let code = lens.len() as u32;
        if collect_meta {
            let ab = a as u8;
            if arr[wlen - 1] == ab {
                let mut max_j = 2u8;
                if wlen >= 2 && arr[wlen - 2] == ab {
                    max_j = 3;
                    if wlen >= 3 && arr[wlen - 3] == ab {
                        max_j = 4;
                    }
                }
                rle_meta
                    .suffix_bands
                    .push(super::super::interval_rle::SuffixBand {
                        dst,
                        span: width,
                        a: ab,
                        max_j,
                    });
            }
            if wlen >= 4
                && super::super::interval_rle::swar_u128_has_interior_quartet(arr, wlen + 1)
            {
                rle_meta
                    .interior_bands
                    .push(super::super::interval_rle::InteriorBand {
                        dst,
                        span: width,
                        code,
                    });
            }
        }
        inline16.push(arr);
        lens.push((wlen + 1) as u8);
        code
    } else {
        let start = spelling.len();
        spelling.extend_from_slice(tape.bytes(p, wlen));
        spelling.push(a as u8);
        let (code, long_flags) = if !long_table.is_empty() {
            let bytes = &spelling[start..];
            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
            let old_raw = long_table[idx];
            let old = if collect_meta {
                (old_raw & 0xFFFF) as usize
            } else {
                old_raw as usize
            };
            if old != 0
                && lens[old] == LONG
                && super::super::long_word(&inline16[old], spelling) == bytes
            {
                spelling.truncate(start);
                (old as u32, (old_raw >> 16) as u8)
            } else {
                let flags = if collect_meta {
                    super::super::interval_rle::scan_long_word_flags(bytes)
                } else {
                    0
                };
                let code = lens.len() as u32;
                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                lens.push(LONG);
                if !collect_meta {
                    long_table[idx] = code;
                } else if code < 65_536 {
                    long_table[idx] = (u32::from(flags) << 16) | code;
                }
                (code, flags)
            }
        } else {
            let flags = if collect_meta {
                let bytes = &spelling[start..];
                super::super::interval_rle::scan_long_word_flags(bytes)
            } else {
                0
            };
            let code = lens.len() as u32;
            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
            lens.push(LONG);
            (code, flags)
        };
        if collect_meta {
            let suff = long_flags & 7;
            if suff >= 2 {
                rle_meta
                    .suffix_bands
                    .push(super::super::interval_rle::SuffixBand {
                        dst,
                        span: width,
                        a: a as u8,
                        max_j: suff,
                    });
            }
            if (long_flags >> 3) != 0 {
                rle_meta
                    .interior_bands
                    .push(super::super::interval_rle::InteriorBand {
                        dst,
                        span: width,
                        code,
                    });
            }
        }
        code
    }
}

impl Kernel {
    /// Arm H: Unpruned #3449 paired-gap (`hole.rs` at c8134358) on c85b6d2c with rle_meta.
    #[cfg(arm_H)]
    fn induced_arm_narrow(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let mut tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let need_arena = 4 * (most + 1) + ns;
        if edges.len() < 4 * ns + need_arena || most >= NARROW_NODES {
            return None;
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (a_words, ids_rest) = arena.split_at_mut(4 * (most + 1));
        let ids = &mut ids_rest[..ns];
        let (a, _) = a_words.as_chunks_mut::<4>();

        let mut t = 0usize;
        let mut y = 0usize;
        let mut widest = 0u32;
        let mut start = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        a[0] = [0; 4];

        for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
            let s = Strip::unpack(sw);
            if start < s.from {
                let w = s.from - start;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, start, s.from);
                }
                widest = widest.max(w);
                t += 1;
                a[t] = [(t - 1) as u32, 0, w, 0];
                gpair(a, y + 1, t);
                y = t;
            }
            t += 1;
            a[t] = [(t - 1) as u32, 0, s.width, flat_atom(s.byte)];
            ids[i] = t as u32;
            widest = widest.max(s.width);
            start = s.from + s.width;
        }
        if start < n {
            let w = n - start;
            if collect_meta {
                update_ret_start(rle_meta, &mut fb, &mut cum_ret, start, n);
            }
            widest = widest.max(w);
            t += 1;
            a[t] = [(t - 1) as u32, 0, w, 0];
            gpair(a, y + 1, t);
            y = t;
        }
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
        let x = t;
        start = 0;
        for &j in image_order.iter() {
            let i = j as usize;
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if start < s.to {
                let w = s.to - start;
                widest = widest.max(w);
                t += 1;
                a[t][0] = (t - 1) as u32;
                a[t][2] = w;
                a[t][3] = 0;
                gpair(a, y + 1, t);
                y = t;
            }
            let b = ids[i] as usize;
            gpair(a, y + 1, b);
            y = b;
            start = s.to + s.width;
        }
        if start < n {
            let w = n - start;
            widest = widest.max(w);
            t += 1;
            a[t][0] = (t - 1) as u32;
            a[t][2] = w;
            a[t][3] = 0;
            gpair(a, y + 1, t);
            y = t;
        }
        if widest > CERTIFIED_WIDTH {
            return None;
        }
        gpair(a, y + 1, 0);
        let w_end = (a[x + 1][1] & 0xffff) as usize;
        if x < t {
            let first = (a[1][1] & 0xffff) as usize;
            let after = (a[t + 1][1] & 0xffff) as usize;
            a[x + 1][0] = 0;
            a[1][0] = t as u32;
            gpair(a, x + 1, first);
            gpair(a, 1, after);
        }
        let h = if y == x {
            0
        } else if y == t {
            1
        } else {
            y + 1
        };
        if h != 0 {
            gpair(a, h, w_end);
        }
        stats.open_nodes = t;
        stats.spirals = false;
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::DISCOVER_BUILD_NS
                .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::NODES_TOTAL
                .fetch_add(t as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_elim = std::time::Instant::now();
        let mut steps = 0usize;
        let (rx, ry, rh) = hole_reduce(a, x, y, h, n, &mut tape, &mut steps)?;
        stats.steps = steps;
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::ELIM_NS
                .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::STEPS_TOTAL
                .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_rel = std::time::Instant::now();
        let first_id = hole_release_plain(a, rx, ry, rh, stats.retained as u32);
        #[cfg(stage_diag)]
        crate::open::stage_diag::RELEASE_NS
            .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);

        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();
        let live_nodes_words = 4 * (t + 1);
        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = first_id;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                let base = id * 4;
                let node_width = live[base + 2];
                let node_word = live[base + 3];
                let width = (end - k).min(node_width - in_node);
                let dst = live[base + 1] + in_node;
                let code = seal_word_band(
                    a_byte,
                    dst,
                    width,
                    node_word,
                    &tape,
                    collect_meta,
                    inline16,
                    lens,
                    spelling,
                    long_table,
                    rle_meta,
                );
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = (live[base] >> 16) as usize;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Some(cursors)
    }

    /// Arm R1: Pre-construction E0 = R cap B excision on shipped out_scratch_flat (Narrow).
    /// Single fused two-pointer merge over strips_raw and image_order skips creating all E0
    /// A-gap/B-gap nodes, all E0 elimination steps, all E0 bottom walks, and all E0 arena/FlatSlice sealing.
    #[cfg(arm_R1)]
    fn induced_arm_narrow(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        if ns == 0 {
            return None;
        }
        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        // Ensure arena capacity fits coalesced surviving nodes (upper bound <= 5*ns + 4; rare overflow declines cleanly)
        let arena_cap_nodes = (edges.len().saturating_sub(4 * ns)) / Narrow::STRIDE;
        let node_limit = arena_cap_nodes.min(NARROW_NODES - 1);
        if node_limit <= ns + 2 {
            return None;
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);

        let ps = &mut endpoint.prune;
        ps.e0_spans.clear();
        ps.exit_shifts.clear();

        let mut e = FlatSliceElim::<Narrow> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }

        let (mut terminals, mut order) = ([(0u32, 0u32); 2], [(0u32, 0u32); 2]);
        let (mut ia, mut ib) = (0usize, 0usize);
        let mut sa = Strip::unpack(&strips_raw[0..3]);
        let mut a_from = sa.from;
        let mut a_end = sa.from + sa.width;
        let mut jb = image_order[0] as usize;
        let mut sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
        let mut b_to = sb.to;
        let mut b_end = sb.to + sb.width;
        let mut emitted_a = false;
        let mut emitted_b = false;

        let mut cur = 0u32;
        let mut ret_a = 0u32;
        let mut ret_b = 0u32;
        let mut cum_core_a = 0u32;
        let mut mass_e0 = 0u32;
        let mut fb = 0usize;
        let mut cum_ret = 0u32;
        let mut pending_imd_w = 0u32;
        let mut pending_imd_ret_a = 0u32;
        let mut pending_dmi_w = 0u32;

        macro_rules! flush_imd {
            () => {
                if pending_imd_w != 0 {
                    if (e.nodes as usize) >= node_limit {
                        return None;
                    }
                    let shift = pending_imd_ret_a - cum_core_a;
                    if ps.exit_shifts.last().is_none_or(|&(_, s)| s != shift) {
                        ps.exit_shifts.push((cum_core_a, shift));
                    }
                    cum_core_a += pending_imd_w;
                    widest = widest.max(pending_imd_w);
                    let id = e.node(pending_imd_w, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                    pending_imd_w = 0;
                }
            };
        }
        macro_rules! flush_dmi {
            () => {
                if pending_dmi_w != 0 {
                    if (e.nodes as usize) >= node_limit {
                        return None;
                    }
                    widest = widest.max(pending_dmi_w);
                    let id = e.node(pending_dmi_w, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                    pending_dmi_w = 0;
                }
            };
        }

        while cur < n {
            let in_a = cur >= a_from;
            let in_b = cur >= b_to;
            if !in_a && !in_b {
                // E0 = A-gap cap B-gap: skip node creation completely!
                flush_imd!();
                flush_dmi!();
                let end = a_from.min(b_to);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                ps.e0_spans.push((ret_b, w, ret_a));
                ret_a += w;
                ret_b += w;
                mass_e0 += w;
                cur = end;
            } else if in_a && !in_b {
                // D \ I
                flush_imd!();
                if !emitted_a {
                    e.append_to(&mut order[0], ia as u32 + 1, 0);
                    emitted_a = true;
                }
                let end = a_end.min(b_to);
                let w = end - cur;
                pending_dmi_w += w;
                ret_b += w;
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
            } else if !in_a && in_b {
                // I \ D
                flush_dmi!();
                if !emitted_b {
                    e.append_to(&mut order[1], jb as u32 + 1, 1);
                    emitted_b = true;
                }
                let end = a_from.min(b_end);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                if pending_imd_w == 0 {
                    pending_imd_ret_a = ret_a;
                }
                pending_imd_w += w;
                ret_a += w;
                cur = end;
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            } else {
                // D cap I
                flush_imd!();
                flush_dmi!();
                if !emitted_a {
                    e.append_to(&mut order[0], ia as u32 + 1, 0);
                    emitted_a = true;
                }
                if !emitted_b {
                    e.append_to(&mut order[1], jb as u32 + 1, 1);
                    emitted_b = true;
                }
                let end = a_end.min(b_end);
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            }
        }
        flush_imd!();
        flush_dmi!();
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
        if cum_core_a == 0 {
            return None;
        }
        let _ = most;
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::DISCOVER_BUILD_NS
                .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::NODES_TOTAL
                .fetch_add(stats.open_nodes as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_elim = std::time::Instant::now();
        let (mut remaining, mut steps) = (n - mass_e0, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::ELIM_NS
                .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::STEPS_TOTAL
                .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_rel = std::time::Instant::now();
        // Assign shifted bottoms along order[1]
        {
            let shifts = &ps.exit_shifts;
            let mut id = Narrow::next(e.a, 0, 1);
            let mut lo = 0u32;
            let mut ei = 0usize;
            while id != 0 {
                let next = Narrow::next(e.a, id, 1);
                while ei + 1 < shifts.len() && lo >= shifts[ei + 1].0 {
                    ei += 1;
                }
                e.set_bottom(id, lo + shifts[ei].1);
                lo += e.width(id);
                id = next;
            }
            assert_eq!(lo, cum_core_a);
        }
        #[cfg(stage_diag)]
        crate::open::stage_diag::RELEASE_NS
            .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);

        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();
        let live_nodes_words = Narrow::STRIDE * e.nodes as usize;
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = Narrow::next(live, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        let mut e0_i = 0usize;
        let e0s = &ps.e0_spans;
        let m_tot = stats.retained as u32;
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                if e0_i < e0s.len() && k >= e0s[e0_i].0 {
                    let (eb, ew, ea) = e0s[e0_i];
                    let off = k - eb;
                    let span = (end - k).min(ew - off);
                    if collect_meta {
                        rle_meta.raw_mass += span as usize;
                    }
                    bands.push(Band::new(k + span, ea + off, a_byte as u32));
                    k += span;
                    if off + span == ew {
                        e0_i += 1;
                    }
                } else {
                    let next_e0 = if e0_i < e0s.len() { e0s[e0_i].0 } else { m_tot };
                    let lim = end.min(next_e0);
                    let base = id as usize * Narrow::STRIDE;
                    let node_width = live[base + 2];
                    let node_word = live[base + 3];
                    let width = (lim - k).min(node_width - in_node);
                    let dst = live[base + Narrow::BOTTOM] + in_node;
                    let code = seal_word_band(
                        a_byte,
                        dst,
                        width,
                        node_word,
                        &tape,
                        collect_meta,
                        inline16,
                        lens,
                        spelling,
                        long_table,
                        rle_meta,
                    );
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = Narrow::next(live, id, 0);
                        in_node = 0;
                    }
                }
            }
        }
        assert_eq!(id, 0);
        assert_eq!(e0_i, e0s.len());
        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Some(cursors)
    }

    /// Arm R1H: Rule R1 (E0 excision) composed with #3449 paired-gap (hole.rs).
    #[cfg(arm_R1H)]
    fn induced_arm_narrow(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        if ns == 0 {
            return None;
        }
        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let mut tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let arena_avail = edges.len().saturating_sub(4 * ns);
        if arena_avail < 4 * (most + 1) + ns || most >= NARROW_NODES {
            return None;
        }
        let max_nodes = ((arena_avail - ns) / 4).saturating_sub(2).min(NARROW_NODES - 2);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (a_words, ids_rest) = arena.split_at_mut(4 * (max_nodes + 2));
        let ids = &mut ids_rest[..ns];
        let (a, _) = a_words.as_chunks_mut::<4>();

        let ps = &mut endpoint.prune;
        ps.e0_spans.clear();
        ps.exit_shifts.clear();
        ps.b_events.clear();

        a[0] = [0; 4];
        let mut t = 0usize;
        let mut y = 0usize;
        let mut widest = 0u32;

        let (mut ia, mut ib) = (0usize, 0usize);
        let mut sa = Strip::unpack(&strips_raw[0..3]);
        let mut a_from = sa.from;
        let mut a_end = sa.from + sa.width;
        let mut jb = image_order[0] as usize;
        let mut sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
        let mut b_to = sb.to;
        let mut b_end = sb.to + sb.width;
        let mut emitted_a = false;
        let mut emitted_b = false;

        let mut cur = 0u32;
        let mut ret_a = 0u32;
        let mut ret_b = 0u32;
        let mut cum_core_a = 0u32;
        let mut mass_e0 = 0u32;
        let mut fb = 0usize;
        let mut cum_ret = 0u32;
        let mut pending_imd_w = 0u32;
        let mut pending_imd_ret_a = 0u32;
        let mut pending_dmi_w = 0u32;

        macro_rules! flush_imd {
            () => {
                if pending_imd_w != 0 {
                    if t >= max_nodes {
                        return None;
                    }
                    let shift = pending_imd_ret_a - cum_core_a;
                    if ps.exit_shifts.last().is_none_or(|&(_, s)| s != shift) {
                        ps.exit_shifts.push((cum_core_a, shift));
                    }
                    cum_core_a += pending_imd_w;
                    widest = widest.max(pending_imd_w);
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, pending_imd_w, 0];
                    gpair(a, y + 1, t);
                    y = t;
                    pending_imd_w = 0;
                }
            };
        }
        macro_rules! flush_dmi {
            () => {
                if pending_dmi_w != 0 {
                    ps.b_events.push(0x8000_0000 | pending_dmi_w);
                    widest = widest.max(pending_dmi_w);
                    pending_dmi_w = 0;
                }
            };
        }

        while cur < n {
            let in_a = cur >= a_from;
            let in_b = cur >= b_to;
            if !in_a && !in_b {
                flush_imd!();
                flush_dmi!();
                let end = a_from.min(b_to);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                ps.e0_spans.push((ret_b, w, ret_a));
                ret_a += w;
                ret_b += w;
                mass_e0 += w;
                cur = end;
            } else if in_a && !in_b {
                flush_imd!();
                if !emitted_a {
                    if t >= max_nodes {
                        return None;
                    }
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, sa.width, flat_atom(sa.byte)];
                    ids[ia] = t as u32;
                    widest = widest.max(sa.width);
                    emitted_a = true;
                }
                let end = a_end.min(b_to);
                let w = end - cur;
                pending_dmi_w += w;
                ret_b += w;
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
            } else if !in_a && in_b {
                flush_dmi!();
                if !emitted_b {
                    ps.b_events.push(jb as u32);
                    emitted_b = true;
                }
                let end = a_from.min(b_end);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                if pending_imd_w == 0 {
                    pending_imd_ret_a = ret_a;
                }
                pending_imd_w += w;
                ret_a += w;
                cur = end;
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            } else {
                flush_imd!();
                flush_dmi!();
                if !emitted_a {
                    if t >= max_nodes {
                        return None;
                    }
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, sa.width, flat_atom(sa.byte)];
                    ids[ia] = t as u32;
                    widest = widest.max(sa.width);
                    emitted_a = true;
                }
                if !emitted_b {
                    ps.b_events.push(jb as u32);
                    emitted_b = true;
                }
                let end = a_end.min(b_end);
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            }
        }
        flush_imd!();
        flush_dmi!();
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
        if widest > CERTIFIED_WIDTH || cum_core_a == 0 {
            return None;
        }
        let x = t;
        for &ev in &ps.b_events {
            if (ev & 0x8000_0000) != 0 {
                if t >= max_nodes {
                    return None;
                }
                let w = ev & 0x7fff_ffff;
                t += 1;
                a[t][0] = (t - 1) as u32;
                a[t][2] = w;
                a[t][3] = 0;
                gpair(a, y + 1, t);
                y = t;
            } else {
                let b = ids[ev as usize] as usize;
                gpair(a, y + 1, b);
                y = b;
            }
        }
        gpair(a, y + 1, 0);
        let w_end = (a[x + 1][1] & 0xffff) as usize;
        if x < t {
            let first = (a[1][1] & 0xffff) as usize;
            let after = (a[t + 1][1] & 0xffff) as usize;
            a[x + 1][0] = 0;
            a[1][0] = t as u32;
            gpair(a, x + 1, first);
            gpair(a, 1, after);
        }
        let h = if y == x {
            0
        } else if y == t {
            1
        } else {
            y + 1
        };
        if h != 0 {
            gpair(a, h, w_end);
        }
        stats.open_nodes = t;
        stats.spirals = false;
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::DISCOVER_BUILD_NS
                .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::NODES_TOTAL
                .fetch_add(t as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_elim = std::time::Instant::now();
        let mut steps = 0usize;
        let (rx, ry, rh) = hole_reduce(a, x, y, h, n - mass_e0, &mut tape, &mut steps)?;
        stats.steps = steps;
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::ELIM_NS
                .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::STEPS_TOTAL
                .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_rel = std::time::Instant::now();
        let first_id = hole_release_shifted(a, rx, ry, rh, cum_core_a, &ps.exit_shifts);
        #[cfg(stage_diag)]
        crate::open::stage_diag::RELEASE_NS
            .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);

        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();
        let live_nodes_words = 4 * (t + 1);
        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = first_id;
        let mut in_node = 0u32;
        let mut k = 0u32;
        let mut e0_i = 0usize;
        let e0s = &ps.e0_spans;
        let m_tot = stats.retained as u32;
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                if e0_i < e0s.len() && k >= e0s[e0_i].0 {
                    let (eb, ew, ea) = e0s[e0_i];
                    let off = k - eb;
                    let span = (end - k).min(ew - off);
                    if collect_meta {
                        rle_meta.raw_mass += span as usize;
                    }
                    bands.push(Band::new(k + span, ea + off, a_byte as u32));
                    k += span;
                    if off + span == ew {
                        e0_i += 1;
                    }
                } else {
                    let next_e0 = if e0_i < e0s.len() { e0s[e0_i].0 } else { m_tot };
                    let lim = end.min(next_e0);
                    let base = id * 4;
                    let node_width = live[base + 2];
                    let node_word = live[base + 3];
                    let width = (lim - k).min(node_width - in_node);
                    let dst = live[base + 1] + in_node;
                    let code = seal_word_band(
                        a_byte,
                        dst,
                        width,
                        node_word,
                        &tape,
                        collect_meta,
                        inline16,
                        lens,
                        spelling,
                        long_table,
                        rle_meta,
                    );
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (live[base] >> 16) as usize;
                        in_node = 0;
                    }
                }
            }
        }
        assert_eq!(id, 0);
        assert_eq!(e0_i, e0s.len());
        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Some(cursors)
    }

    /// Arm R2H: Rule R2b (E0 excision + whole img_pure & dom_pure pre-contraction) composed with #3449 paired-gap.
    #[cfg(arm_R2H)]
    fn induced_arm_narrow(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        if ns == 0 {
            return None;
        }
        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let mut tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let arena_avail = edges.len().saturating_sub(4 * ns);
        if arena_avail < 4 * (most + 1) + ns || most >= NARROW_NODES {
            return None;
        }
        let max_nodes = ((arena_avail - ns) / 4).saturating_sub(2).min(NARROW_NODES - 2);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (a_words, ids_rest) = arena.split_at_mut(4 * (max_nodes + 2));
        let ids = &mut ids_rest[..ns];
        let (a, _) = a_words.as_chunks_mut::<4>();

        let ps = &mut endpoint.prune;
        ps.e0_spans.clear();
        ps.exit_shifts.clear();
        ps.iso_spans.clear();
        ps.a_pieces.clear();
        ps.b_pieces.clear();
        ps.t1_list.clear();
        ps.b_suf.clear();
        ps.dom_has_dci.clear();
        ps.dom_has_dci.resize(ns, 0);
        ps.img_has_dci.clear();
        ps.img_has_dci.resize(ns, 0);
        ps.dom_ret_b.clear();
        ps.dom_ret_b.resize(ns, 0);
        ps.img_ret_a.clear();
        ps.img_ret_a.resize(ns, 0);

        // Pass 1: single two-pointer sweep over strips_raw and image_order
        let (mut ia, mut ib) = (0usize, 0usize);
        let mut sa = Strip::unpack(&strips_raw[0..3]);
        let mut a_from = sa.from;
        let mut a_end = sa.from + sa.width;
        let mut jb = image_order[0] as usize;
        let mut sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
        let mut b_to = sb.to;
        let mut b_end = sb.to + sb.width;
        let mut emitted_a = false;
        let mut emitted_b = false;

        let mut cur = 0u32;
        let mut ret_a = 0u32;
        let mut ret_b = 0u32;
        let mut mass_e0 = 0u32;
        let mut fb = 0usize;
        let mut cum_ret = 0u32;

        while cur < n {
            let in_a = cur >= a_from;
            let in_b = cur >= b_to;
            if !in_a && !in_b {
                let end = a_from.min(b_to);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                ps.e0_spans.push((ret_b, w, ret_a));
                ret_a += w;
                ret_b += w;
                mass_e0 += w;
                cur = end;
            } else if in_a && !in_b {
                if !emitted_a {
                    ps.dom_ret_b[ia] = ret_b;
                    ps.a_pieces.push((ia as u32, 0, 0)); // strip ia in A-order
                    emitted_a = true;
                }
                let end = a_end.min(b_to);
                let w = end - cur;
                ps.b_pieces.push((0x8000_0000 | ia as u32, w, ret_b)); // D\I piece tagged by ia
                ret_b += w;
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
            } else if !in_a && in_b {
                if !emitted_b {
                    ps.img_ret_a[jb] = ret_a;
                    ps.b_pieces.push((jb as u32, 0, 0)); // strip jb in B-order
                    emitted_b = true;
                }
                let end = a_from.min(b_end);
                let w = end - cur;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, cur, end);
                }
                ps.a_pieces.push((0x8000_0000 | jb as u32, w, ret_a)); // I\D piece tagged by jb
                ret_a += w;
                cur = end;
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            } else {
                ps.dom_has_dci[ia] = 1;
                ps.img_has_dci[jb] = 1;
                if !emitted_a {
                    ps.a_pieces.push((ia as u32, 0, 0));
                    emitted_a = true;
                }
                if !emitted_b {
                    ps.b_pieces.push((jb as u32, 0, 0));
                    emitted_b = true;
                }
                let end = a_end.min(b_end);
                cur = end;
                if cur == a_end {
                    ia += 1;
                    emitted_a = false;
                    if ia < ns {
                        sa = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        a_from = sa.from;
                        a_end = sa.from + sa.width;
                    } else {
                        a_from = n;
                        a_end = n;
                    }
                }
                if cur == b_end {
                    ib += 1;
                    emitted_b = false;
                    if ib < ns {
                        jb = image_order[ib] as usize;
                        sb = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        b_to = sb.to;
                        b_end = sb.to + sb.width;
                    } else {
                        b_to = n;
                        b_end = n;
                    }
                }
            }
        }
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }

        // Build 1..=x (order[0]: !dom_pure strips + unabsorbed I\D gaps) and collect iso_spans + t1_list
        a[0] = [0; 4];
        let mut t = 0usize;
        let mut widest = 0u32;
        let mut skipped_mass = mass_e0;

        // First scan a_pieces: build nodes 1..=x in exact A-order!
        // Note: I\D pieces in a_pieces are ALSO in exact ret_a order!
        // Wait: an img_pure strip's image piece appears in a_pieces at its EXACT ret_a position,
        // while the strip itself appears in a_pieces at its domain from position.
        // So we record t1_list in a_pieces order (ret_a order) using negative/tagged strip index
        // for img_pure strips, and resolve strip idx -> ids[idx] right after the a_pieces loop!
        let mut pi = 0usize;
        let ap_len = ps.a_pieces.len();
        while pi < ap_len {
            let (tag, w0, ra0) = ps.a_pieces[pi];
            if (tag & 0x8000_0000) != 0 {
                let jb = (tag & 0x7fff_ffff) as usize;
                if ps.img_has_dci[jb] == 0 {
                    // Whole strip jb is img_pure!
                    if ps.dom_has_dci[jb] != 0 {
                        // img_pure-only -> pre-terminal in terminals[1] at this exact ret_a!
                        ps.t1_list.push((0x8000_0000 | jb as u32, w0, ra0));
                    }
                    // (If dom_pure too -> iso_1step, handled below!)
                    pi += 1;
                } else {
                    // Unabsorbed I\D gap -> coalesce adjacent truly contiguous unabsorbed I\D pieces
                    let mut w_sum = w0;
                    pi += 1;
                    while pi < ap_len {
                        let (t2, w2, ra2) = ps.a_pieces[pi];
                        if (t2 & 0x8000_0000) != 0
                            && ps.img_has_dci[(t2 & 0x7fff_ffff) as usize] != 0
                            && ra2 == ra0 + w_sum
                        {
                            w_sum += w2;
                            pi += 1;
                        } else {
                            break;
                        }
                    }
                    if t >= max_nodes {
                        return None;
                    }
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, w_sum, 0];
                    widest = widest.max(w_sum);
                    ps.t1_list.push((t as u32, w_sum, ra0));
                }
            } else {
                let s_i = tag as usize;
                let s = Strip::unpack(&strips_raw[3 * s_i..3 * s_i + 3]);
                let dp = ps.dom_has_dci[s_i] == 0;
                let ip = ps.img_has_dci[s_i] == 0;
                if dp && ip {
                    // Isolated 1-step strip! (in exact increasing dom_ret_b order!)
                    ps.iso_spans
                        .push((ps.dom_ret_b[s_i], s.width, ps.img_ret_a[s_i], s.byte));
                    skipped_mass += 2 * s.width;
                } else if !dp {
                    // Stays in order[0] (either internal or img_pure-only)
                    if t >= max_nodes {
                        return None;
                    }
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, s.width, flat_atom(s.byte)];
                    ids[s_i] = t as u32;
                    widest = widest.max(s.width);
                    if ip {
                        skipped_mass += s.width;
                    }
                } else {
                    // dom_pure-only -> skipped from order[0], will live in terminals[0] (x+1..=t)!
                    skipped_mass += s.width;
                }
                pi += 1;
            }
        }
        let x = t;

        // Now allocate terminals[0] nodes (x+1..=t) in exact ret_b order!
        // Unabsorbed D\I pieces (tagged with ia where dom_has_dci[ia] != 0) AND dom_pure-only strips
        // BOTH appear in exact ret_b order in ps.b_pieces!
        // Wait: in ps.b_pieces, D\I pieces appear in ret_b order (with cur == domain pos),
        // while dom_pure-only strips' D\I piece ALSO appears at their exact dom_ret_b position!
        // Let's walk ps.b_pieces once to:
        // (1) allocate x+1..=t in exact ret_b order for unabsorbed D\I gaps AND dom_pure-only strips
        // (2) build ps.b_suf (B-order suffix: !img_pure strips + unabsorbed D\I gaps)!
        let mut pb = 0usize;
        let bp_len = ps.b_pieces.len();
        while pb < bp_len {
            let (tag, w0, rb0) = ps.b_pieces[pb];
            if (tag & 0x8000_0000) != 0 {
                let ia_i = (tag & 0x7fff_ffff) as usize;
                if ps.dom_has_dci[ia_i] == 0 {
                    // Whole strip ia_i is dom_pure!
                    if ps.img_has_dci[ia_i] != 0 {
                        // dom_pure-only: allocate its node in terminals[0] (x+1..=t) right here in ret_b order!
                        if t >= max_nodes {
                            return None;
                        }
                        let s = Strip::unpack(&strips_raw[3 * ia_i..3 * ia_i + 3]);
                        t += 1;
                        a[t] = [(t - 1) as u32, 0, s.width, flat_atom(s.byte)];
                        ids[ia_i] = t as u32;
                        widest = widest.max(s.width);
                    }
                    pb += 1;
                } else {
                    // Unabsorbed D\I gap: coalesce consecutive truly contiguous unabsorbed D\I pieces
                    let mut w_sum = w0;
                    pb += 1;
                    while pb < bp_len {
                        let (t2, w2, rb2) = ps.b_pieces[pb];
                        if (t2 & 0x8000_0000) != 0
                            && ps.dom_has_dci[(t2 & 0x7fff_ffff) as usize] != 0
                            && rb2 == rb0 + w_sum
                        {
                            w_sum += w2;
                            pb += 1;
                        } else {
                            break;
                        }
                    }
                    if t >= max_nodes {
                        return None;
                    }
                    t += 1;
                    a[t] = [(t - 1) as u32, 0, w_sum, 0];
                    widest = widest.max(w_sum);
                    ps.b_suf.push(t as u32);
                }
            } else {
                let jb_i = tag as usize;
                if ps.img_has_dci[jb_i] != 0 {
                    // !img_pure strip: stays in B-suffix (its id will be in ids[jb_i])
                    ps.b_suf.push(0x8000_0000 | jb_i as u32);
                }
                pb += 1;
            }
        }

        if widest > CERTIFIED_WIDTH {
            return None;
        }

        // Handle completely solved block (remaining == 0, t == 0) or malformed cycle
        let mut cum_core_a = 0u32;
        let first_id = if t == 0 {
            if n != skipped_mass {
                return None;
            }
            stats.open_nodes = 0;
            stats.steps = 0;
            stats.spirals = false;
            0usize
        } else {
            if x == 0 || x == t || n <= skipped_mass {
                return None;
            }
            // Pair B-prefix (terminals[1]) in exact ret_a order + build exit_shifts
            let mut y = 0usize;
            for &(entry, w, ra) in &ps.t1_list {
                let nid = if (entry & 0x8000_0000) != 0 {
                    ids[(entry & 0x7fff_ffff) as usize] as usize
                } else {
                    entry as usize
                };
                let shift = ra - cum_core_a;
                if ps.exit_shifts.last().is_none_or(|&(_, s)| s != shift) {
                    ps.exit_shifts.push((cum_core_a, shift));
                }
                cum_core_a += w;
                gpair(a, y + 1, nid);
                y = nid;
            }
            // Pair B-suffix
            for &ev in &ps.b_suf {
                let nid = if (ev & 0x8000_0000) != 0 {
                    ids[(ev & 0x7fff_ffff) as usize] as usize
                } else {
                    ev as usize
                };
                gpair(a, y + 1, nid);
                y = nid;
            }
            gpair(a, y + 1, 0);
            let w_end = (a[x + 1][1] & 0xffff) as usize;
            let first = (a[1][1] & 0xffff) as usize;
            let after = (a[t + 1][1] & 0xffff) as usize;
            a[x + 1][0] = 0;
            a[1][0] = t as u32;
            gpair(a, x + 1, first);
            gpair(a, 1, after);
            let h = if y == x {
                0
            } else if y == t {
                1
            } else {
                y + 1
            };
            if h != 0 {
                gpair(a, h, w_end);
            }
            stats.open_nodes = t;
            stats.spirals = false;
            #[cfg(stage_diag)]
            {
                crate::open::stage_diag::DISCOVER_BUILD_NS
                    .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                crate::open::stage_diag::NODES_TOTAL
                    .fetch_add(t as u64, std::sync::atomic::Ordering::Relaxed);
            }

            #[cfg(stage_diag)]
            let t_elim = std::time::Instant::now();
            let mut steps = 0usize;
            let (rx, ry, rh) = hole_reduce(a, x, y, h, n - skipped_mass, &mut tape, &mut steps)?;
            stats.steps = steps;
            #[cfg(stage_diag)]
            {
                crate::open::stage_diag::ELIM_NS
                    .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                crate::open::stage_diag::STEPS_TOTAL
                    .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
            }

            #[cfg(stage_diag)]
            let t_rel = std::time::Instant::now();
            let fid = hole_release_shifted(a, rx, ry, rh, cum_core_a, &ps.exit_shifts);
            #[cfg(stage_diag)]
            crate::open::stage_diag::RELEASE_NS
                .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            fid
        };

        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();
        let live_nodes_words = 4 * (t + 1);
        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = first_id;
        let mut in_node = 0u32;
        let mut k = 0u32;
        let mut e0_i = 0usize;
        let mut iso_i = 0usize;
        let e0s = &ps.e0_spans;
        let isos = &ps.iso_spans;
        let m_tot = stats.retained as u32;
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                let e0_start = if e0_i < e0s.len() { e0s[e0_i].0 } else { m_tot };
                let iso_start = if iso_i < isos.len() { isos[iso_i].0 } else { m_tot };
                if k >= e0_start {
                    let (eb, ew, ea) = e0s[e0_i];
                    let off = k - eb;
                    let span = (end - k).min(ew - off);
                    if collect_meta {
                        rle_meta.raw_mass += span as usize;
                    }
                    bands.push(Band::new(k + span, ea + off, a_byte as u32));
                    k += span;
                    if off + span == ew {
                        e0_i += 1;
                    }
                } else if k >= iso_start {
                    let (ib0, iw, ia0, sbyte) = isos[iso_i];
                    let off = k - ib0;
                    let span = (end - k).min(iw - off);
                    let dst = ia0 + off;
                    let mut arr = [0u8; INLINE];
                    arr[0] = sbyte;
                    arr[1] = a_byte as u8;
                    let code = lens.len() as u32;
                    if collect_meta {
                        rle_meta.raw_mass += (span as usize) * 2;
                        if sbyte == a_byte as u8 {
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span,
                                    a: a_byte as u8,
                                    max_j: 2,
                                });
                        }
                    }
                    inline16.push(arr);
                    lens.push(2);
                    bands.push(Band::new(k + span, dst, code));
                    k += span;
                    if off + span == iw {
                        iso_i += 1;
                    }
                } else {
                    let lim = end.min(e0_start).min(iso_start);
                    let base = id * 4;
                    let node_width = live[base + 2];
                    let node_word = live[base + 3];
                    let width = (lim - k).min(node_width - in_node);
                    let dst = live[base + 1] + in_node;
                    let code = seal_word_band(
                        a_byte,
                        dst,
                        width,
                        node_word,
                        &tape,
                        collect_meta,
                        inline16,
                        lens,
                        spelling,
                        long_table,
                        rle_meta,
                    );
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (live[base] >> 16) as usize;
                        in_node = 0;
                    }
                }
            }
        }
        assert_eq!(id, 0);
        assert_eq!(e0_i, e0s.len());
        assert_eq!(iso_i, isos.len());
        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Some(cursors)
    }
}

#[cfg(arm_R1G)]
impl Kernel {
    /// Arm R1G: Gap-only two-pointer merge for Rule R1 (E0 = R cap B excision) on out_scratch_flat.
    /// Eliminates Loop 1 (strip width/word written inline during A-advance) and completely skips
    /// synchronizing strips inside D cap I (85% of n): A and B only synchronize on gaps!
    fn induced_arm_narrow(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        _most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        if ns == 0 {
            return None;
        }
        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let arena_cap_nodes = (edges.len().saturating_sub(4 * ns)) / Narrow::STRIDE;
        let node_limit = arena_cap_nodes.min(NARROW_NODES - 1);
        if node_limit <= ns + 2 {
            return None;
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);

        let ps = &mut endpoint.prune;
        ps.e0_spans.clear();
        ps.exit_shifts.clear();

        let mut e = FlatSliceElim::<Narrow> {
            a: arena,
            tape,
            nodes: ns as u32 + 1, // reserve 0 (sentinel) and 1..=ns (strips)
            _links: std::marker::PhantomData,
        };
        e.set_width(0, 0);
        e.set_word(0, 0);

        let (mut terminals, mut order) = ([(0u32, 0u32); 2], [(0u32, 0u32); 2]);
        let mut widest = 0u32;
        let mut ia = 0usize;
        let mut a_pos = 0u32;
        let mut ib = 0usize;
        let mut b_pos = 0u32;

        let mut ret_a = 0u32;
        let mut ret_b = 0u32;
        let mut cum_core_a = 0u32;
        let mut mass_e0 = 0u32;
        let mut fb = 0usize;
        let mut cum_ret = 0u32;

        // Advance A through contiguous domain strips, writing strip nodes inline and returning next A-gap [a_lo, a_hi)
        macro_rules! next_a_gap {
            ($a_lo:ident, $a_hi:ident) => {
                loop {
                    if ia < ns {
                        let s = Strip::unpack(&strips_raw[3 * ia..3 * ia + 3]);
                        if s.from == a_pos {
                            let id = ia as u32 + 1;
                            e.set_width(id, s.width);
                            e.set_word(id, flat_atom(s.byte));
                            widest = widest.max(s.width);
                            e.append_to(&mut order[0], id, 0);
                            a_pos += s.width;
                            ia += 1;
                            continue;
                        }
                        $a_lo = a_pos;
                        $a_hi = s.from;
                        a_pos = s.from;
                        break;
                    } else if a_pos < n {
                        $a_lo = a_pos;
                        $a_hi = n;
                        a_pos = n;
                        break;
                    } else {
                        $a_lo = n;
                        $a_hi = n;
                        break;
                    }
                }
            };
        }

        // Advance B through contiguous image strips, returning next B-gap [b_lo, b_hi)
        macro_rules! next_b_gap {
            ($b_lo:ident, $b_hi:ident) => {
                loop {
                    if ib < ns {
                        let jb = image_order[ib] as usize;
                        let s = Strip::unpack(&strips_raw[3 * jb..3 * jb + 3]);
                        if s.to == b_pos {
                            e.append_to(&mut order[1], jb as u32 + 1, 1);
                            b_pos += s.width;
                            ib += 1;
                            continue;
                        }
                        $b_lo = b_pos;
                        $b_hi = s.to;
                        b_pos = s.to;
                        break;
                    } else if b_pos < n {
                        $b_lo = b_pos;
                        $b_hi = n;
                        b_pos = n;
                        break;
                    } else {
                        $b_lo = n;
                        $b_hi = n;
                        break;
                    }
                }
            };
        }

        macro_rules! emit_imd {
            ($lo:expr, $hi:expr) => {{
                let w = $hi - $lo;
                if (e.nodes as usize) >= node_limit {
                    return None;
                }
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, $lo, $hi);
                }
                let shift = ret_a - cum_core_a;
                if ps.exit_shifts.last().is_none_or(|&(_, s)| s != shift) {
                    ps.exit_shifts.push((cum_core_a, shift));
                }
                cum_core_a += w;
                ret_a += w;
                widest = widest.max(w);
                let id = e.node(w, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }};
        }

        macro_rules! emit_dmi {
            ($w:expr) => {{
                let w = $w;
                if (e.nodes as usize) >= node_limit {
                    return None;
                }
                ret_b += w;
                widest = widest.max(w);
                let id = e.node(w, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }};
        }

        let (mut a_lo, mut a_hi);
        let (mut b_lo, mut b_hi);
        next_a_gap!(a_lo, a_hi);
        next_b_gap!(b_lo, b_hi);

        while a_lo < n || b_lo < n {
            if a_hi <= b_lo {
                emit_imd!(a_lo, a_hi);
                next_a_gap!(a_lo, a_hi);
            } else if b_hi <= a_lo {
                emit_dmi!(b_hi - b_lo);
                next_b_gap!(b_lo, b_hi);
            } else {
                let ov_lo = a_lo.max(b_lo);
                let ov_hi = a_hi.min(b_hi);
                if a_lo < ov_lo {
                    emit_imd!(a_lo, ov_lo);
                }
                if b_lo < ov_lo {
                    emit_dmi!(ov_lo - b_lo);
                }
                // E0 overlap [ov_lo, ov_hi): skip creating both A-gap and B-gap nodes!
                let w = ov_hi - ov_lo;
                if collect_meta {
                    update_ret_start(rle_meta, &mut fb, &mut cum_ret, ov_lo, ov_hi);
                }
                ps.e0_spans.push((ret_b, w, ret_a));
                ret_a += w;
                ret_b += w;
                mass_e0 += w;
                if ov_hi == a_hi {
                    next_a_gap!(a_lo, a_hi);
                } else {
                    a_lo = ov_hi;
                }
                if ov_hi == b_hi {
                    next_b_gap!(b_lo, b_hi);
                } else {
                    b_lo = ov_hi;
                }
            }
        }
        debug_assert_eq!(ia, ns);
        debug_assert_eq!(ib, ns);
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
        if cum_core_a == 0 {
            return None;
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::DISCOVER_BUILD_NS
                .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::NODES_TOTAL
                .fetch_add(stats.open_nodes as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_elim = std::time::Instant::now();
        let (mut remaining, mut steps) = (n - mass_e0, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::ELIM_NS
                .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::STEPS_TOTAL
                .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        }

        #[cfg(stage_diag)]
        let t_rel = std::time::Instant::now();
        {
            let shifts = &ps.exit_shifts;
            let mut id = Narrow::next(e.a, 0, 1);
            let mut lo = 0u32;
            let mut ei = 0usize;
            let mut next_cut = if shifts.len() > 1 { shifts[1].0 } else { u32::MAX };
            let mut cur_shift = shifts[0].1;
            while id != 0 {
                let next = Narrow::next(e.a, id, 1);
                while lo >= next_cut {
                    ei += 1;
                    cur_shift = shifts[ei].1;
                    next_cut = if ei + 1 < shifts.len() { shifts[ei + 1].0 } else { u32::MAX };
                }
                e.set_bottom(id, lo + cur_shift);
                lo += e.width(id);
                id = next;
            }
            assert_eq!(lo, cum_core_a);
        }
        #[cfg(stage_diag)]
        crate::open::stage_diag::RELEASE_NS
            .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);

        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();
        let live_nodes_words = Narrow::STRIDE * e.nodes as usize;
        let tape = e.tape;
        const LONG_TABLE: usize = 1024;
        let (header, arena2) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena2.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0usize; 256];
        let mut id = Narrow::next(live, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        let mut e0_i = 0usize;
        let e0s = &ps.e0_spans;
        let m_tot = stats.retained as u32;
        let mut e0_start = e0s.first().map_or(m_tot, |x| x.0);
        for a_byte in 0..256 {
            cursors[a_byte] = bands.len();
            let end = k + thin[a_byte];
            while k < end {
                if k >= e0_start {
                    let (eb, ew, ea) = e0s[e0_i];
                    let off = k - eb;
                    let span = (end - k).min(ew - off);
                    if collect_meta {
                        rle_meta.raw_mass += span as usize;
                    }
                    bands.push(Band::new(k + span, ea + off, a_byte as u32));
                    k += span;
                    if off + span == ew {
                        e0_i += 1;
                        e0_start = e0s.get(e0_i).map_or(m_tot, |x| x.0);
                    }
                } else {
                    let lim = end.min(e0_start);
                    let base = id as usize * Narrow::STRIDE;
                    let node_width = live[base + 2];
                    let node_word = live[base + 3];
                    let width = (lim - k).min(node_width - in_node);
                    let dst = live[base + Narrow::BOTTOM] + in_node;
                    let code = seal_word_band(
                        a_byte,
                        dst,
                        width,
                        node_word,
                        &tape,
                        collect_meta,
                        inline16,
                        lens,
                        spelling,
                        long_table,
                        rle_meta,
                    );
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = Narrow::next(live, id, 0);
                        in_node = 0;
                    }
                }
            }
        }
        assert_eq!(id, 0);
        assert_eq!(e0_i, e0s.len());
        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Some(cursors)
    }
}
