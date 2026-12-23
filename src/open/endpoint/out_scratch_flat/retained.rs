//! Narrow arena construction in retained coordinates on the merged worker stack
//! (research feature `retained-ranks`, post-`OpenCells::cap`, no `split-flatq`).
//!
//! Emits all domain nodes (gaps and thick strips) in L-order first, recording each strip's
//! `(thin_rank, node_id)` directly into `image` (`edges[3*ns..5*ns]`), then emits image gaps
//! from successive differences of thin ranks in stable byte order. Because the top cyclic list
//! is a rotation of `[domain_end+1..=last, 1..=domain_end]`, closure requires only six scalar
//! link updates instead of three passes and a random `image_order` gather.
//!
//! An image strip starts at `thin_rank + previous_thick_width`, and the preceding strip ended at
//! `previous_rank + the same previous_thick_width`, so successive gaps are identical in retained
//! and absolute coordinates.
//!
//! **Safety (B5):** `#![forbid(unsafe_code)]`; every slice access is bounds-checked and every
//! precondition of `FlatSliceElim::<Narrow>::eliminate_narrow`'s Invariant I is asserted before
//! returning.

#![forbid(unsafe_code)]

use super::flat_atom;

#[cfg(test)]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn rank_nodes_from_edges(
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
    rank_nodes_from_edges_meta::<false>(ns, n, m, thin, thick, strips_raw, image, a, tape_limit, None)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn rank_nodes_from_edges_meta<const WITH_META: bool>(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
    mut rle_meta: Option<(&[u32; 256], &mut [u32; 257])>,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = &mut image[..2 * ns];
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    let (mut cum_ret, mut fb) = (0u32, 0usize);
    a[..4].fill(0);
    // Write both neighbours when the successor arrives. This also writes the
    // head to the sentinel on the very first append.
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    // The provisional next link of the last node in each range is replaced
    // during closure. Every bottom link starts at zero. Flat atoms always have
    // offsets 0..=255, within `tape_limit`.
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
            if WITH_META {
                if let Some((first, ret_start)) = rle_meta.as_mut() {
                    while fb < 256 && first[fb] <= x {
                        ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && first[fb] < from {
                        ret_start[fb] = cum_ret + (first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += from - x;
                }
            }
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
        if WITH_META {
            if let Some((first, ret_start)) = rle_meta.as_mut() {
                while fb < 256 && first[fb] <= x {
                    ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && first[fb] < n {
                    ret_start[fb] = cum_ret + (first[fb] - x);
                    fb += 1;
                }
                cum_ret += n - x;
            }
        }
        emit!(n - x, 0);
        bottom!(last);
    }
    if WITH_META {
        if let Some((_, ret_start)) = rle_meta.as_mut() {
            while fb <= 256 {
                ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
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
        // No stale header value can ever become an out-of-arena link.
        assert!(pair[1] > 0 && pair[1] <= domain_end);
        bottom!(pair[1]);
        x = rank;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    // The retained primary guarantees at least one terminal on each axis.
    // Top is [domain_end+1..=last, 1..=domain_end]. Bottom is already in
    // sequence except for the pending tail and the sentinel's back link.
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

#[cfg(all(test, feature = "retained-ranks"))]
mod tests {
    use super::super::*;
    use super::rank_nodes_from_edges;
    use crate::open::LIMIT;

    // Independent absolute-position model. A label is either a domain
    // strip number, a domain gap number, or an image gap number.
    type Item = (usize, u32, u32);

    struct EdgeInput {
        ns: usize,
        n: u32,
        m: u32,
        thin: [u32; 256],
        thick: [u32; 256],
        strips_raw: Vec<u32>,
    }

    fn build_edges(runs: &[(u8, u32)], p: u32) -> EdgeInput {
        let mut thin = [0u32; 256];
        let mut thick = [0u32; 256];
        let mut strips_raw = Vec::new();
        let (mut pos, mut m) = (0u32, 0u32);
        let mut emit_piece = |c: u8, x: u32, w: u32, keep: bool| {
            let a = usize::from(c);
            if keep {
                thin[a] += w;
                m += w;
            } else {
                strips_raw.extend_from_slice(&[x, thin[a], (w << 8) | u32::from(c)]);
                thick[a] += 1;
            }
        };
        for &(c, w) in runs {
            let end = pos + w;
            if w > LIMIT && (pos..end).contains(&p) {
                if pos < p {
                    emit_piece(c, pos, p - pos, false);
                }
                emit_piece(c, p, 1, true);
                if p + 1 < end {
                    emit_piece(c, p + 1, end - p - 1, false);
                }
            } else {
                emit_piece(c, pos, w, w <= LIMIT);
            }
            pos = end;
        }
        EdgeInput {
            ns: strips_raw.len() / 3,
            n: pos,
            m,
            thin,
            thick,
            strips_raw,
        }
    }

    fn model(runs: &[(u8, u32)], p: u32) -> (Vec<Item>, Vec<Item>) {
        let mut counts = [0u32; 256];
        for &(b, w) in runs {
            counts[usize::from(b)] += w;
        }
        let mut bases = crate::open::starts(counts);
        let (mut x, mut d, mut f) = (0u32, Vec::new(), Vec::new());
        for &(b, w) in runs {
            let y = bases[usize::from(b)];
            if w > LIMIT {
                let mut push = |offset: u32, width: u32| {
                    if width != 0 {
                        let item = (d.len(), width, flat_atom(b));
                        d.push((x + offset, item));
                        f.push((y + offset, item));
                    }
                };
                if (x..x + w).contains(&p) {
                    push(0, p - x);
                    push(p + 1 - x, x + w - p - 1);
                } else {
                    push(0, w);
                }
            }
            x += w;
            bases[usize::from(b)] += w;
        }
        f.sort_unstable();
        let mut next = d.len();
        let mut axis = |strips: Vec<(u32, Item)>| {
            let (mut end, mut order, mut gaps) = (0u32, Vec::new(), Vec::new());
            for (i, item) in strips.into_iter().chain([(x, (0, 0, 0))]) {
                if i > end {
                    let gap = (next, i - end, 0);
                    gaps.push(gap);
                    order.push(gap);
                    next += 1;
                }
                if item.1 != 0 {
                    order.push(item);
                }
                end = i + item.1;
            }
            (order, gaps)
        };
        let (d, mut dg) = axis(d);
        let (f, mut fg) = axis(f);
        fg.extend(d);
        dg.extend(f);
        (fg, dg)
    }

    fn check_order(runs: &[(u8, u32)], p: u32, eliminate: bool) {
        let inp = build_edges(runs, p);
        let mut image = vec![u32::MAX; 2 * inp.ns];
        let mut a = vec![u32::MAX; 4 * (3 * inp.ns + 3)];
        let (nodes, widest) = rank_nodes_from_edges(
            inp.ns,
            inp.n,
            inp.m,
            &inp.thin,
            &inp.thick,
            &inp.strips_raw,
            &mut image,
            &mut a,
            4096,
        );
        let (top, bot) = model(runs, p);
        assert_eq!(nodes as usize, top.len() + 1);
        assert_eq!(widest, top.iter().map(|x| x.1).max().unwrap());
        let mut ids = vec![0u32; top.len()];
        for (side, axis) in [top, bot].iter().enumerate() {
            let mut prev = 0u32;
            let mut seen = vec![false; nodes as usize];
            for &(label, w, atom) in axis {
                let id = Narrow::next(&a, prev, side);
                assert!(id > 0 && id < nodes && !seen[id as usize]);
                seen[id as usize] = true;
                assert_eq!(Narrow::prev(&a, id, side), prev);
                let i = id as usize * 4;
                assert_eq!((a[i + 2], a[i + 3]), (w, atom));
                if side == 0 {
                    ids[label] = id;
                } else {
                    assert_eq!(ids[label], id);
                }
                prev = id;
            }
            assert_eq!(Narrow::next(&a, prev, side), 0);
            assert_eq!(Narrow::prev(&a, 0, side), prev);
        }
        if !eliminate {
            return;
        }
        let run = |fast: bool| {
            let mut mem = vec![0u8; 4128];
            let mut buf = a.clone();
            let mut e = FlatSliceElim::<Narrow> {
                a: &mut buf,
                tape: FlatSlice::create(&mut mem).unwrap(),
                nodes,
                avx2: true,
                _links: std::marker::PhantomData,
            };
            let (mut remaining, mut steps) = (inp.n, 0usize);
            #[cfg(target_endian = "little")]
            assert!(e.narrow_sound());
            if fast {
                e.eliminate_plain(&mut remaining, &mut steps);
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps);
            }
            #[cfg(target_endian = "little")]
            assert!(e.narrow_sound());
            let mut live = Vec::new();
            for side in [0, 1] {
                let mut id = 0u32;
                loop {
                    let prev = Narrow::prev(e.a, id, side);
                    let next = Narrow::next(e.a, id, side);
                    assert_eq!(Narrow::prev(e.a, next, side), id);
                    live.push((side, id, prev, next, e.width(id), e.word(id)));
                    id = next;
                    if id == 0 {
                        break;
                    }
                    assert!(live.len() < nodes as usize * 2);
                }
            }
            (
                remaining,
                steps,
                e.tape.stop,
                e.tape.failed,
                live,
                e.tape.v[..e.tape.stop].to_vec(),
            )
        };
        assert_eq!(run(false), run(true));
    }

    #[test]
    fn miri_retained_link_and_tape_bounds() {
        check_order(&[(7, 16)], 1, true);
        check_order(&[(0, 17)], 0, true);
        check_order(&[(0, 17)], 8, true);
        check_order(&[(255, 17)], 16, true);
        check_order(&[(255, 17), (0, 26), (255, 19), (23, 3), (0, 45)], 24, true);
    }

    #[cfg(not(miri))]
    #[test]
    fn retained_generated_orders() {
        let mut seed = 0x110bd1a2e5u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        for i in 0..4096 {
            let mut r = Vec::new();
            let mut end = 0u32;
            let mut c = next() as u8;
            for _ in 0..1 + next() % 64 {
                c = c.wrapping_add(1 + (next() % 5) as u8);
                let w = 1 + next() % if i % 2 == 0 { 33 } else { 300 };
                r.push((c, w));
                end += w;
            }
            check_order(&r, next() % end, true);
        }
    }

    #[cfg(not(miri))]
    /// B5 note N2 (release-0-5-35): a `thick` table one short leaves the last image pair
    /// unwritten. Prefilled with a valid rank (`m`) and a stale id, it passes the rank check and
    /// must be refused by the stale-id guard (`pair[1] > 0 && pair[1] <= domain_end`), never
    /// become a link out of the arena.
    #[test]
    #[should_panic(expected = "pair[1] > 0 && pair[1] <= domain_end")]
    fn retained_stale_image_id_is_refused() {
        let inp = build_edges(&[(1, 2), (3, 20), (9, 20), (1, 2)], 0);
        assert_eq!((inp.ns, inp.thick[3], inp.thick[9]), (2, 1, 1));
        let mut thick = inp.thick;
        thick[3] -= 1;
        let mut image: Vec<u32> = [inp.m, u32::MAX].repeat(inp.ns);
        let mut a = vec![u32::MAX; 4 * (3 * inp.ns + 3)];
        rank_nodes_from_edges(
            inp.ns,
            inp.n,
            inp.m,
            &inp.thin,
            &thick,
            &inp.strips_raw,
            &mut image,
            &mut a,
            4096,
        );
    }

    #[test]
    fn retained_narrow_boundary_and_refusals() {
        let mut kernel = Kernel::default();
        // ns == 0 (thin-only)
        let inp0 = build_edges(&[(5, 12), (9, 4)], 3);
        assert_eq!(inp0.ns, 0);
        check_order(&[(5, 12), (9, 4)], 3, true);

        // Interleave thin and thick runs at exact Narrow boundary (ns = 21844 => most = 65535 <= 65536)
        let mut r = Vec::new();
        for i in 0..21844 {
            r.push(((i % 3) as u8, 1));
            r.push((((i + 2) % 3) as u8, 17));
        }
        r.push((3, 1));
        let inp = build_edges(&r, 0);
        assert_eq!(inp.ns, 21844);
        assert!(!kernel.wide(inp.ns));
        check_order(&r, 0, false);

        // Short-tape refusal leaves strips_raw completely untouched for fallback
        let saved = inp.strips_raw.clone();
        kernel.edges = inp.strips_raw.clone();
        kernel
            .edges
            .resize(5 * inp.ns + 4 * Kernel::nodes_most(inp.ns), 0);
        assert!(kernel
            .induced_rank_edges(
                inp.ns,
                inp.n,
                inp.m,
                &inp.thin,
                &inp.thick,
                None,
                &mut Counts::default(),
                &mut [],
            )
            .is_none());
        assert_eq!(&kernel.edges[..3 * inp.ns], &saved[..]);

        // Wide boundary (ns = 21845 => most = 65538 > 65536)
        r.push((7, 17));
        let inp_wide = build_edges(&r, 0);
        assert!(kernel.wide(inp_wide.ns));
        let saved_w = inp_wide.strips_raw.clone();
        kernel.edges = inp_wide.strips_raw.clone();
        kernel
            .edges
            .resize(5 * inp_wide.ns + 4 * Kernel::nodes_most(inp_wide.ns), 0);
        assert!(kernel
            .induced_rank_edges(
                inp_wide.ns,
                inp_wide.n,
                inp_wide.m,
                &inp_wide.thin,
                &inp_wide.thick,
                None,
                &mut Counts::default(),
                &mut [0u8; 8192],
            )
            .is_none());
        assert_eq!(&kernel.edges[..3 * inp_wide.ns], &saved_w[..]);
    }

    #[test]
    fn ret_start_matches_reference() {
        use super::rank_nodes_from_edges_meta;
        let cases: &[(&[(u8, u32)], u32)] = &[
            (&[(b'a', 5), (b'b', 30), (b'c', 3), (b'a', 20), (b'z', 1)], 0),
            (&[(b'b', 25), (b'a', 4), (b'c', 20), (b'a', 17), (b'd', 2)], 25),
            (&[(b'm', 50), (b'a', 3), (b'm', 40)], 10),
            (&[(b'a', 1), (b'b', 20), (b'b', 18), (b'c', 22)], 12),
            (&[(b'x', 3), (b'y', 25), (b'z', 30)], 6),
        ];
        for &(runs, p) in cases {
            let inp = build_edges(runs, p);
            let mut all = [0u32; 256];
            for &(b, w) in runs {
                all[usize::from(b)] += w;
            }
            let first = crate::open::starts(all);
            // Reference: classic ret_start computation from domain gaps.
            let mut want = [0u32; 257];
            let (mut x, mut cum_ret, mut fb) = (0u32, 0u32, 0usize);
            for sw in inp.strips_raw.chunks_exact(3) {
                let from = sw[0];
                let w = sw[2] >> 8;
                if x < from {
                    while fb < 256 && first[fb] <= x {
                        want[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && first[fb] < from {
                        want[fb] = cum_ret + (first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += from - x;
                }
                x = from + w;
            }
            if x < inp.n {
                while fb < 256 && first[fb] <= x {
                    want[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && first[fb] < inp.n {
                    want[fb] = cum_ret + (first[fb] - x);
                    fb += 1;
                }
                cum_ret += inp.n - x;
            }
            while fb <= 256 {
                want[fb] = cum_ret;
                fb += 1;
            }
            let mut got = [u32::MAX; 257];
            let mut image = vec![0u32; 2 * inp.ns];
            let mut a = vec![0u32; 4 * (3 * inp.ns + 3)];
            rank_nodes_from_edges_meta::<true>(
                inp.ns,
                inp.n,
                inp.m,
                &inp.thin,
                &inp.thick,
                &inp.strips_raw,
                &mut image,
                &mut a,
                4096,
                Some((&first, &mut got)),
            );
            assert_eq!(got, want, "runs={runs:?} p={p}");
            assert_eq!(got[256], inp.m);
        }
    }
}
