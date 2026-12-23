use crate::types::*;

/// Verbatim copy of `src/open/endpoint/out_scratch_flat/retained.rs::rank_nodes_from_edges`
/// (commit 0164e72d, 0.5.35 default `in-memory` and `stream` routes).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn rank_nodes_from_edges_verbatim(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = &mut image[..2 * ns];
    let base = starts(*thin);
    let mut write = starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let thin_before = sw[1];
        let wb = sw[2];
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        if x < from {
            emit!(from - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k..k + 2].copy_from_slice(&[base[c] + thin_before, last]);
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        emit!(n - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit!(rank - x, 0);
            bottom!(last);
        }
        assert!(pair[1] > 0 && pair[1] <= domain_end);
        bottom!(pair[1]);
        x = rank;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

/// Verbatim copy of classic `src/open/endpoint/out_scratch_flat.rs:550-630`
/// (0.5.35 `decode_parallel` Program route with `COLLECT_META = true`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn construct_classic_verbatim<const COLLECT_META: bool>(
    ns: usize,
    n: u32,
    strips_raw: &[u32],
    image_order: &[u32],
    a: &mut [u32],
    tape_limit: usize,
    rle_meta: &mut RleMeta,
) -> (u32, u32) {
    let mut nodes: u32 = 0;
    macro_rules! node {
        ($w:expr, $word:expr) => {{
            let id = nodes;
            let word: u32 = $word;
            assert!((word & FLAT_MASK) as usize <= tape_limit);
            nodes += 1;
            let at = id as usize * 4;
            a[at] = 0;
            a[at + 1] = 0;
            a[at + 2] = $w;
            a[at + 3] = word;
            id
        }};
    }
    macro_rules! append_to {
        ($list:expr, $id:expr, $side:expr) => {{
            let list: &mut (u32, u32) = $list;
            let id: u32 = $id;
            let side: usize = $side;
            assert!(id < nodes && list.1 < nodes);
            if list.1 == 0 {
                list.0 = id;
            } else {
                Narrow::set_next(a, list.1, side, id);
            }
            Narrow::set_prev(a, id, side, list.1);
            list.1 = id;
        }};
    }
    macro_rules! close {
        ($side:expr, $first:expr, $second:expr) => {{
            let side: usize = $side;
            let mut prev = 0u32;
            for (head, tail) in [$first, $second] {
                if tail == 0 {
                    continue;
                }
                assert!(head < nodes && tail < nodes);
                Narrow::set_next(a, prev, side, head);
                Narrow::set_prev(a, head, side, prev);
                prev = tail;
            }
            Narrow::set_next(a, prev, side, 0);
            Narrow::set_prev(a, 0, side, prev);
        }};
    }

    node!(0, 0);
    let mut widest = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        node!(s.width, flat_atom(s.byte));
        widest = widest.max(s.width);
    }
    let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
    let mut x = 0u32;
    let mut cum_ret = 0u32;
    let mut fb = 0usize;
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if x < s.from {
            if COLLECT_META {
                while fb < 256 && rle_meta.first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && rle_meta.first[fb] < s.from {
                    rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                    fb += 1;
                }
                cum_ret += s.from - x;
            }
            widest = widest.max(s.from - x);
            let id = node!(s.from - x, 0);
            append_to!(&mut order[0], id, 0);
            append_to!(&mut terminals[1], id, 1);
        }
        append_to!(&mut order[0], i as u32 + 1, 0);
        x = s.from + s.width;
    }
    if x < n {
        if COLLECT_META {
            while fb < 256 && rle_meta.first[fb] <= x {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
            while fb < 256 && rle_meta.first[fb] < n {
                rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                fb += 1;
            }
            cum_ret += n - x;
        }
        widest = widest.max(n - x);
        let id = node!(n - x, 0);
        append_to!(&mut order[0], id, 0);
        append_to!(&mut terminals[1], id, 1);
    }
    if COLLECT_META {
        while fb <= 256 {
            rle_meta.ret_start[fb] = cum_ret;
            fb += 1;
        }
    }
    x = 0;
    for &i in image_order.iter() {
        let idx = i as usize;
        let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
        if x < s.to {
            widest = widest.max(s.to - x);
            let id = node!(s.to - x, 0);
            append_to!(&mut order[1], id, 1);
            append_to!(&mut terminals[0], id, 0);
        }
        append_to!(&mut order[1], i + 1, 1);
        x = s.to + s.width;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = node!(n - x, 0);
        append_to!(&mut order[1], id, 1);
        append_to!(&mut terminals[0], id, 0);
    }
    for side in 0..2 {
        close!(side, terminals[side], order[side]);
    }
    (nodes, widest)
}

/// Verbatim copy of `FlatSliceElim::<Narrow>::assign_bottom`
/// (`src/open/endpoint/out_scratch_flat.rs:1444-1468`).
#[inline(never)]
pub fn assign_bottom_verbatim(a: &mut [u32], rows: u32) {
    let mut first = Narrow::next(a, 0, 1);
    let mut last = Narrow::prev(a, 0, 1);
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = Narrow::next(a, first, 1);
        let prev = Narrow::prev(a, last, 1);
        let width = a[first as usize * 4 + 2];
        hi -= a[last as usize * 4 + 2];
        a[first as usize * 4 + 1] = lo;
        a[last as usize * 4 + 1] = hi;
        lo += width;
        if next == last {
            assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        a[first as usize * 4 + 1] = lo;
        lo += a[first as usize * 4 + 2];
    }
    assert_eq!(lo, hi);
}

/// Verbatim copy of `elim_seal` (`src/open/endpoint/out_scratch_flat.rs:710-868`).
#[inline(never)]
pub fn elim_seal_verbatim<const COLLECT_META: bool>(
    n: u32,
    thin: &[u32; 256],
    live: &[u32],
    tape: &FlatSlice<'_>,
    header: &mut [u32],
    out: &mut SealOut,
) {
    let long_table = if header.len() >= LONG_TABLE {
        header[..LONG_TABLE].fill(0);
        &mut header[..LONG_TABLE]
    } else {
        &mut [][..]
    };
    let inline16 = &mut out.inline16;
    let lens = &mut out.lens;
    let spelling = &mut out.spelling;
    let bands = &mut out.bands;
    let rle_meta = &mut out.rle_meta;

    begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
    let mut cursors = [0usize; 256];
    let mut id = Narrow::next(live, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256usize {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let node_width = live[id as usize * 4 + 2];
            let node_word = live[id as usize * 4 + 3];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = live[id as usize * 4 + 1] + in_node;
            let (p, wlen) = tape.get(node_word);
            if COLLECT_META {
                rle_meta.raw_mass += (width as usize) * (wlen + 1);
            }
            let code = if wlen == 0 {
                a as u32
            } else if wlen < INLINE {
                let mut arr = tape.short_array(p);
                arr[wlen] = a as u8;
                let code = lens.len() as u32;
                if COLLECT_META {
                    let ab = a as u8;
                    if arr[wlen - 1] == ab {
                        let mut max_j = 2u8;
                        if wlen >= 2 && arr[wlen - 2] == ab {
                            max_j = 3;
                            if wlen >= 3 && arr[wlen - 3] == ab {
                                max_j = 4;
                            }
                        }
                        rle_meta.suffix_bands.push(SuffixBand {
                            dst,
                            span: width,
                            a: ab,
                            max_j,
                        });
                    }
                    if wlen >= 4 && swar_u128_has_interior_quartet(arr, wlen + 1) {
                        rle_meta.interior_bands.push(InteriorBand {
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
                    let old = if COLLECT_META {
                        (old_raw & 0xFFFF) as usize
                    } else {
                        old_raw as usize
                    };
                    if old != 0 && lens[old] == LONG && long_word(&inline16[old], spelling) == bytes {
                        spelling.truncate(start);
                        (old as u32, (old_raw >> 16) as u8)
                    } else {
                        let flags = if COLLECT_META {
                            scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        if !COLLECT_META {
                            long_table[idx] = code;
                        } else if code < 65_536 {
                            long_table[idx] = (u32::from(flags) << 16) | code;
                        }
                        (code, flags)
                    }
                } else {
                    let flags = if COLLECT_META {
                        scan_long_word_flags(&spelling[start..])
                    } else {
                        0
                    };
                    let code = lens.len() as u32;
                    inline16.push(long_slot(start as u32, spelling.len() as u32));
                    lens.push(LONG);
                    (code, flags)
                };
                if COLLECT_META {
                    let suff = long_flags & 7;
                    if suff >= 2 {
                        rle_meta.suffix_bands.push(SuffixBand {
                            dst,
                            span: width,
                            a: a as u8,
                            max_j: suff,
                        });
                    }
                    if (long_flags >> 3) != 0 {
                        rle_meta.interior_bands.push(InteriorBand {
                            dst,
                            span: width,
                            code,
                        });
                    }
                }
                code
            };
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = Narrow::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    if COLLECT_META {
        rle_meta.valid = true;
    }
    out.cursors = cursors;
}
