//! Narrow arena in retained coordinates.
//! Emit domain nodes, then image gaps. Their top order is a rotation
//! of these two consecutive ranges. Top and bottom use the same sentinel.
//! Image gaps are successive differences of thin ranks in stable byte order.
//! An image strip starts at thin_rank + previous_thick_width, and the
//! preceding strip ended at previous_rank + the same previous_thick_width.
use super::flat_atom;

#[inline(always)]
pub(super) fn rank_nodes(
    sr: &crate::runs::split16::SplitRuns,
    header: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
) -> (u32, u32) {
    let ns = sr.ns;
    let most = 3 * ns + 3;
    assert!(ns == sr.raw_strips.len() && most <= 65536 && a.len() >= 4 * most);
    assert!(tape_limit >= 255 && sr.m > 0);
    let image = &mut header[..2 * ns];
    let base = crate::open::starts(sr.thin_cnt);
    let mut write = crate::open::starts(sr.thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0, 0);
    a[..4].fill(0);
    // Write both neighbours when the successor arrives. This also
    // writes the head to the sentinel on the very first append.
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    // The provisional next link of the last node in each range
    // is replaced during closure. Every bottom link starts at zero.
    // Flat atoms always have offsets 0..=255, within tape_limit.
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
    for r in &sr.raw_strips {
        if x < r.from {
            emit!(r.from - x, 0);
            bottom!(last);
        }
        let c = (r.wb & 255) as usize;
        let w = r.wb >> 8;
        emit!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k..k + 2].copy_from_slice(&[base[c] + r.thin_before, last]);
        write[c] += 1;
        x = r.from + w;
    }
    if x < sr.n as u32 {
        emit!(sr.n as u32 - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        if x < rank {
            emit!(rank - x, 0);
            bottom!(last);
        }
        // No stale header value can ever become an out-of-arena link.
        assert!(pair[1] > 0 && pair[1] <= domain_end);
        bottom!(pair[1]);
        x = rank;
    }
    if x < sr.m {
        emit!(sr.m - x, 0);
        bottom!(last);
    }
    // The retained primary guarantees at least one terminal on each axis.
    // Top is [domain_end+1..last, 1..domain_end]. Bottom is already in
    // sequence, except for the pending tail and the sentinel's back link.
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
    use super::rank_nodes;
    use crate::runs::split16::SplitRuns;

    // Independent absolute-position model. A label is either a domain
    // strip number, a domain gap number, or an image gap number.
    type Item = (usize, u32, u32);
    fn model(runs: &[(u8, u32)], p: u32) -> (Vec<Item>, Vec<Item>) {
        let mut counts = [0; 256];
        for &(b, w) in runs {
            counts[b as usize] += w;
        }
        let mut bases = crate::open::starts(counts);
        let (mut x, mut d, mut f) = (0, Vec::new(), Vec::new());
        for &(b, w) in runs {
            let y = bases[b as usize];
            if w > 16 {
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
            bases[b as usize] += w;
        }
        f.sort_unstable();
        let mut next = d.len();
        let mut axis = |strips: Vec<(u32, Item)>| {
            let (mut end, mut order, mut gaps) = (0, Vec::new(), Vec::new());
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
        let sr = SplitRuns::retained_test_runs(runs, p);
        let mut h = vec![u32::MAX; 4 * sr.ns];
        let mut a = vec![u32::MAX; 4 * (3 * sr.ns + 3)];
        let (nodes, widest) = rank_nodes(&sr, &mut h, &mut a, 4096);
        let (top, bot) = model(runs, p);
        assert_eq!(nodes as usize, top.len() + 1);
        assert_eq!(widest, top.iter().map(|x| x.1).max().unwrap());
        let mut ids = vec![0; top.len()];
        for (side, axis) in [top, bot].iter().enumerate() {
            let mut prev = 0;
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
                _links: std::marker::PhantomData,
            };
            let (mut remaining, mut steps) = (sr.n as u32, 0);
            #[cfg(all(feature = "elim-v6b", target_endian = "little"))]
            assert!(e.narrow_sound());
            if fast {
                #[cfg(feature = "elim-v6b")]
                e.eliminate_plain(&mut remaining, &mut steps);
                #[cfg(not(feature = "elim-v6b"))]
                e.eliminate::<false>(&mut remaining, &mut steps);
            } else {
                e.eliminate::<false>(&mut remaining, &mut steps);
            }
            // Popped nodes can retain different, unused links. Check I
            // over *all* nodes and compare everything the seal reads,
            // as in narrow_tests::same in the parent module.
            #[cfg(all(feature = "elim-v6b", target_endian = "little"))]
            assert!(e.narrow_sound());
            let mut live = Vec::new();
            for side in [0, 1] {
                let mut id = 0;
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
            let mut end = 0;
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
    #[test]
    fn retained_narrow_boundary_and_refusals() {
        let mut kernel = Kernel::default();
        let mut r = Vec::new();
        // Interleave thin and thick runs, with large terminal counts
        for i in 0..21844 {
            r.push(((i % 3) as u8, 1));
            r.push((((i + 2) % 3) as u8, 17));
        }
        r.push((3, 1));
        let sr = SplitRuns::retained_test_runs(&r, 0);
        assert!(!kernel.wide(sr.ns));
        check_order(&r, 0, false);
        assert!(kernel
            .induced_rank(&sr, &mut Counts::default(), &mut [])
            .is_none());
        r.push((7, 17));
        let sr = SplitRuns::retained_test_runs(&r, 0);
        assert!(kernel.wide(sr.ns));
        assert!(kernel
            .induced_rank(&sr, &mut Counts::default(), &mut [0u8; 8192])
            .is_none());
    }
}
