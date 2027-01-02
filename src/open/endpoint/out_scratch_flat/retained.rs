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

/// The retained rank of each byte's first row (`interval_rle::RleMeta::ret_start`), read off as
/// the domain nodes are written: a deferred program's RLE1 edit asks for it
#[cfg(feature = "program-ranks")]
pub(super) struct Starts<'a> {
    first: &'a [u32; 256],
    to: &'a mut [u32; 257],
    b: usize,
    /// `first[b]`, or past every row once all are done
    next: u32,
}

#[cfg(feature = "program-ranks")]
impl<'a> Starts<'a> {
    pub(super) fn new(first: &'a [u32; 256], to: &'a mut [u32; 257]) -> Self {
        let next = first[0];
        Starts {
            first,
            to,
            b: 0,
            next,
        }
    }

    /// Every first row before the strip `[from, from + w)` ends, `kept` rows retained before
    /// it. A first row inside the strip has the rank of the next retained row.
    #[inline(always)]
    fn before(&mut self, from: u32, w: u32, kept: u32) {
        while self.next < from + w {
            self.to[self.b] = kept - from.saturating_sub(self.next);
            self.b += 1;
            self.next = self.first.get(self.b).copied().unwrap_or(u32::MAX);
        }
    }
}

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
    #[cfg(feature = "program-ranks")] mut starts: Option<Starts<'_>>,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = &mut image[..2 * ns];
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    // the retained rows before the current strip
    #[cfg(feature = "program-ranks")]
    let mut kept = 0u32;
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
        #[cfg(feature = "program-ranks")]
        {
            kept += from - x;
            if let Some(s) = starts.as_mut() {
                s.before(from, w, kept);
            }
        }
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
        #[cfg(feature = "program-ranks")]
        {
            kept += n - x;
        }
        emit!(n - x, 0);
        bottom!(last);
    }
    #[cfg(feature = "program-ranks")]
    if let Some(s) = starts.as_mut() {
        s.before(n, 1, kept);
        s.to[256] = m;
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
        #[cfg(feature = "program-ranks")]
        let (first, before) = {
            // each byte's first row, and by counting how many retained rows come before it
            let mut kept = vec![true; inp.n as usize];
            for s in inp.strips_raw.chunks_exact(3) {
                kept[s[0] as usize..(s[0] + (s[2] >> 8)) as usize].fill(false);
            }
            let mut rows = [0u32; 256];
            for &(c, w) in runs {
                rows[usize::from(c)] += w;
            }
            let first = crate::open::starts(rows);
            let before = move |x: u32| kept[..x as usize].iter().filter(|&&k| k).count() as u32;
            (first, before)
        };
        #[cfg(feature = "program-ranks")]
        let mut ret_start = [u32::MAX; 257];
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
            #[cfg(feature = "program-ranks")]
            Some(super::Starts::new(&first, &mut ret_start)),
        );
        #[cfg(feature = "program-ranks")]
        {
            for (c, &x) in first.iter().enumerate() {
                assert_eq!(ret_start[c], before(x), "byte {c}");
            }
            assert_eq!(ret_start[256], inp.m);
        }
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
            #[cfg(feature = "program-ranks")]
            None,
        );
    }

    /// The positioned arena of `runs`, checked link by link: both rings close over every node
    /// and hold the same width, each strip keeps its width and letter, and elimination is sound.
    /// `None` if the fast path declined.
    fn check_positions(runs: &[(u8, u32)], p: u32, stale: Option<u32>) -> Option<()> {
        let inp = build_edges(runs, p);
        let mut rows = [0u32; 256];
        for &(c, w) in runs {
            rows[usize::from(c)] += w;
        }
        let mut meta = super::RleMeta {
            first: crate::open::starts(rows),
            ..Default::default()
        };
        let mut hdr = vec![u32::MAX; 5 * inp.ns];
        let mut a = vec![u32::MAX; 65536 + 4 * (inp.ns + 2)];
        let mut thick = inp.thick;
        if let Some(id) = stale {
            // a `thick` table one short leaves the last record as the header held it
            let c = thick.iter().rposition(|&k| k > 0).unwrap();
            let b = thick[..c].iter().rposition(|&k| k > 0).unwrap();
            thick[b] -= 1;
            let packed = if id <= 0xFFFF { id | (17 << 16) } else { id };
            hdr[super::WORDS * (inp.ns - 1)..super::WORDS * inp.ns]
                .copy_from_slice(&[inp.m, packed]);
        }
        let (slots, widest, removed) = super::project_gaps(
            inp.ns,
            inp.n,
            inp.m,
            &inp.thin,
            &thick,
            &inp.strips_raw,
            &mut hdr,
            &mut a,
            4096,
            &mut meta,
        )?;
        assert!(removed <= inp.m);
        let mut mass = [0u32; 2];
        for side in [0, 1] {
            let mut seen = vec![false; slots as usize];
            let mut id = 0u32;
            loop {
                let next = Narrow::next(&a, id, side);
                assert!(next < slots && !seen[next as usize]);
                assert_eq!(Narrow::prev(&a, next, side), id);
                seen[next as usize] = true;
                id = next;
                if id == 0 {
                    break;
                }
                let w = a[4 * id as usize + 2];
                assert!(w > 0 && w <= widest.max(CERTIFIED_WIDTH));
                mass[side] += w;
            }
            assert!(seen.iter().all(|&s| s));
        }
        assert_eq!(mass[0], mass[1]);
        for (i, s) in inp.strips_raw.chunks_exact(3).enumerate() {
            let cell = &a[4 * (i + 1)..4 * (i + 2)];
            assert_eq!((cell[2], cell[3]), (s[2] >> 8, flat_atom(s[2] as u8)));
        }
        let mut mem = vec![0u8; 65536];
        let e = FlatSliceElim::<Narrow> {
            a: &mut a,
            tape: FlatSlice::create(&mut mem).unwrap(),
            nodes: slots,
            avx2: true,
            _links: std::marker::PhantomData,
        };
        #[cfg(target_endian = "little")]
        assert!(e.narrow_sound());
        let mut e = e;
        let (mut remaining, mut steps) = (inp.n - removed, 0usize);
        e.eliminate_plain(&mut remaining, &mut steps);
        #[cfg(target_endian = "little")]
        assert!(e.narrow_sound());
        Some(())
    }

    fn generated_runs(next: &mut impl FnMut() -> u32, most: u32) -> (Vec<(u8, u32)>, u32) {
        let (mut r, mut end, mut c) = (Vec::new(), 0u32, next() as u8);
        for _ in 0..most / 2 + next() % most {
            c = c.wrapping_add(1 + (next() % 5) as u8);
            let w = 1 + next() % 90;
            r.push((c, w));
            end += w;
        }
        (r, next() % end)
    }

    #[test]
    fn miri_positioned_links_are_sound() {
        let mut seed = 0x9e3779b9u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let cases = if cfg!(miri) { 2 } else { 2048 };
        let mut built = 0;
        for _ in 0..cases {
            let (r, p) = generated_runs(&mut next, 48);
            built += usize::from(check_positions(&r, p, None).is_some());
        }
        assert!(built > cases / 2, "{built}");
    }

    #[cfg(not(miri))]
    #[test]
    fn positioned_stale_ids_are_refused() {
        let runs: Vec<(u8, u32)> = (0..24).map(|i| ((i % 7) as u8, 20 + i % 3)).collect();
        assert!(check_positions(&runs, 5, None).is_some());
        for id in [0, 26, 16384, u32::MAX] {
            let refused = std::panic::catch_unwind(|| check_positions(&runs, 5, Some(id)));
            assert!(!matches!(refused, Ok(Some(()))), "{id}");
        }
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
                &mut Counts::default(),
                &mut [0u8; 8192],
            )
            .is_none());
        assert_eq!(&kernel.edges[..3 * inp_wide.ns], &saved_w[..]);
    }
}

const WORDS: usize = 2;
const RECOVER_WORDS: usize = 4;
// Sparse RLE1 discovery, before the first elimination. The projections need
// only the stable strip entries and the already-computed retained counts.
use crate::open::interval_rle::{Hit, RleMeta};

/// Row `i` of a table of `K`-word rows (`as_chunks` is newer than the crate's Rust 1.80).
/// With `i` widened from 32 bits the range cannot overflow, which leaves one bounds check.
#[inline(always)]
fn row<const K: usize>(table: &[u32], i: usize) -> &[u32; K] {
    table[K * i..K * i + K].try_into().unwrap()
}

#[inline(always)]
fn row_mut<const K: usize>(table: &mut [u32], i: usize) -> &mut [u32; K] {
    (&mut table[K * i..K * i + K]).try_into().unwrap()
}

struct Images<'a, const COMPACT: bool> {
    records: &'a [u32],
    strips: &'a [u32],
    base: &'a [u32; 256],
    n: u32,
    m: u32,
}

impl<const COMPACT: bool> Images<'_, COMPACT> {
    #[inline(always)]
    fn len(&self) -> usize {
        if COMPACT {
            self.records.len() / WORDS
        } else {
            self.records.len() / RECOVER_WORDS
        }
    }
    #[inline(always)]
    fn y(&self, i: usize) -> u32 {
        if COMPACT {
            self.records[2 * i]
        } else {
            row::<RECOVER_WORDS>(self.records, i)[1]
        }
    }
    #[inline(always)]
    fn source(&self, i: usize) -> (u32, u32) {
        if COMPACT {
            let wid = self.records[2 * i + 1];
            let id = (wid & 0xFFFF) as usize;
            let w = wid >> 16;
            (self.strips[3 * (id - 1)], w)
        } else {
            let [_, _, x, w] = *row::<RECOVER_WORDS>(self.records, i);
            (x, w)
        }
    }
    #[inline(always)]
    fn rank(&self, i: usize) -> u32 {
        if COMPACT {
            let id = (self.records[2 * i + 1] & 0xFFFF) as usize;
            let s = row::<3>(self.strips, id - 1);
            self.base[(s[2] & 255) as usize] + s[1]
        } else {
            row::<RECOVER_WORDS>(self.records, i)[0]
        }
    }

    // Index immediately after the Y interval that can contain z.
    #[inline(always)]
    fn after(&self, z: u32) -> usize {
        let mut i = 0;
        let mut count = self.len();
        if count == 0 {
            return 0;
        }
        while count > 1 {
            let half = count / 2;
            let next = i + half;
            i = if self.y(next) <= z { next } else { i };
            count -= half;
        }
        i + usize::from(self.y(i) <= z)
    }
}

struct Project<'a, const COMPACT: bool> {
    images: Images<'a, COMPACT>,
    hits: &'a mut Vec<Hit>,
    queries: usize,
    rows: u32,
}

impl<const COMPACT: bool> Project<'_, COMPACT> {
    // tag 2 = suffix-2, 1 = suffix-3, 0 = suffix-4.
    // h>0 on a projected triple means a fully interior quartet at len-h.
    #[inline]
    fn record(&mut self, k: u32, width: u32, byte: u8, tag: u32) -> Option<()> {
        if self.hits.len() >= 128 || width > 4095 - self.rows {
            return None;
        }
        if tag > 2 {
            // The original interior search advances five places on a
            // match. Only disjoint or well separated windows are free
            // of this ordering dependence. Otherwise use the old scan.
            for v in &*self.hits {
                let other = v.j & 65535;
                if other > 2
                    && tag.abs_diff(other) < 5
                    && k < v.row + (v.j >> 16)
                    && v.row < k + width
                {
                    return None;
                }
            }
        }
        self.rows += width;
        self.hits.push(Hit {
            row: k,
            letter: byte,
            j: (width << 16) | tag,
        });
        Some(())
    }

    // Splits carry only the suffix of the currently examined interval.
    // No recursion. Unrooted cycles also consume the finite search budget.
    #[inline(never)]
    fn inverse(&mut self, mut z: u32, mut width: u32, c: u8, suffix: u32) -> Option<()> {
        let mut saved = [(0u32, 0u32, 0u32); 16];
        let mut sp = 0;
        let mut h = 0;
        loop {
            if self.queries == 1024 {
                return None;
            }
            self.queries += 1;
            let g = &self.images;
            let i = g.after(z);
            let (part, dst, inside) = if i > 0 && {
                let (_, w) = g.source(i - 1);
                z - g.y(i - 1) < w
            } {
                let (x, w) = g.source(i - 1);
                let off = z - g.y(i - 1);
                (width.min(w - off), x + off, true)
            } else {
                let (next, rank) = if i == g.len() {
                    (g.n, g.m)
                } else {
                    (g.y(i), g.rank(i))
                };
                let left = next - z;
                (width.min(left), rank.checked_sub(left)?, false)
            };
            if part == 0 {
                return None;
            }
            if part < width {
                *saved.get_mut(sp)? = (z + part, width - part, h);
                sp += 1;
            }
            if !inside {
                let tag = if h == 0 { suffix } else { 2 + h };
                self.record(dst, part, c, tag)?;
            } else if suffix == 0 {
                z = dst;
                width = part;
                h += 1;
                continue;
            }
            if sp == 0 {
                return Some(());
            }
            sp -= 1;
            (z, width, h) = saved[sp];
        }
    }

    #[inline(never)]
    fn gather(&mut self, first: &[u32; 256], active: &[u32; 256]) -> Option<()> {
        // (left, right, translated left). Local to one byte, ordered on both
        // axes. No permanent or block-sized interval list.
        let mut scratch = [(0u32, 0u32, 0u32); 256];
        for (c, &window) in active.iter().enumerate() {
            let start = (window & 65535) as usize;
            let stop = (window >> 16) as usize;
            if start == stop {
                continue;
            }
            let f = first[c];
            let end = first.get(c + 1).copied().unwrap_or(self.images.n);
            let d = scratch.get_mut(..stop.checked_sub(start)?)?;
            let mut lo = f;
            let mut hi = end;
            if start > 0 {
                let (_, w) = self.images.source(start - 1);
                lo = lo.max(self.images.y(start - 1) + w);
            }
            if stop < self.images.len() {
                hi = hi.min(self.images.y(stop));
            }
            let (left, _) = self.images.source(start);
            if left < f {
                lo = self.images.y(start) + (f - left);
            }
            let (right, w) = self.images.source(stop - 1);
            if right + w > end {
                hi = self.images.y(stop - 1) + (end - right);
            }
            let c = c as u8;
            for (offset, item) in d.iter_mut().enumerate() {
                let a = start + offset;
                let (x, w) = self.images.source(a);
                let (l, r) = (f.max(x), end.min(x + w));
                *item = (l, r, self.images.y(a) + (l - x));
                let (u, v) = (l.max(lo), r.min(hi));
                if u < v {
                    self.inverse(u, v - u, c, 2)?;
                }
            }
            let (mut i, mut j, mut k) = (0, 0, 0);
            while i < d.len() && j < d.len() {
                let (x, e, y) = d[i];
                let (a, b, t) = d[j];
                let last = t + (b - a);
                let (l, r) = (x.max(t), e.min(last));
                if l < r {
                    // Preimage in j has at least two thick occurrences.
                    let p = a + (l - t);
                    let length = r - l;
                    let (u, v) = (p.max(lo), (p + length).min(hi));
                    if u < v {
                        self.inverse(u, v - u, c, 1)?;
                    }
                    let low = y + (l - x);
                    let high = low + length;
                    while k < d.len() {
                        let (xk, ek, _) = d[k];
                        if xk >= high {
                            break;
                        }
                        let (u, v) = (low.max(xk), high.min(ek));
                        if u < v {
                            self.inverse(p + (u - low), v - u, c, 0)?;
                        }
                        if ek > high {
                            break;
                        }
                        k += 1;
                    }
                }
                i += usize::from(e <= last);
                j += usize::from(last <= e);
            }
        }
        Some(())
    }
}

// Same narrow emission order as retained::rank_nodes_from_edges.
// Store compact 2-word ranks in the original 5s header. No access to the tape here.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn position_nodes(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    hdr: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
    meta: &mut RleMeta,
) -> (u32, u32, u32) {
    if let Some(triple) = project_gaps(ns, n, m, thin, thick, strips_raw, hdr, a, tape_limit, meta)
    {
        return triple;
    }
    // A declined attempt has written only the arena, the records and `meta`: all are rebuilt.
    let (slots, width) =
        recover_positions(ns, n, m, thin, thick, strips_raw, hdr, a, tape_limit, meta);
    (slots, width, 0)
}

#[allow(clippy::too_many_arguments)]
fn project_gaps(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    hdr: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
    meta: &mut RleMeta,
) -> Option<(u32, u32, u32)> {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && hdr.len() >= WORDS * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    if !(2..=0x7FFF).contains(&ns) || hdr.len() < 2 * ns + 2 * (ns + 1) {
        return None;
    }
    let a = &mut a[..4 * most];
    let (image, hdr_rest) = hdr.split_at_mut(WORDS * ns);
    let pairs = &mut hdr_rest[..2 * (ns + 1)];
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let mut last = 0u32;
    let (mut x, mut widest) = (0u32, 0u32);
    let mut kept = 0u32;
    a[..4].fill(0);

    let mut active = [0u32; 256];
    let mut fb = 0;
    let mut begin = 0;
    let mut next = meta.first[1];
    meta.ret_start[0] = 0;
    macro_rules! before {
        ($from:expr, $stop:expr, $byte:expr) => {
            while next < $stop {
                let end = write[fb] + u32::from($byte == fb && $from < next);
                active[fb] = begin | (end << 16);
                fb += 1;
                meta.ret_start[fb] = kept - $from.saturating_sub(next);
                if fb == 256 {
                    break;
                }
                begin = write[fb];
                next = meta.first.get(fb + 1).copied().unwrap_or(n);
            }
        };
    }

    // Pass 1: emit strip nodes 1..=ns in L-order, record compact non-empty domain gaps into
    // `pairs` inside `hdr[2*ns..]`, and scatter compact 8B image entries `[rank, id | (w << 16)]`
    // into `image` (`hdr[..2*ns]`, ~26 KiB/block, L1d-resident).
    let mut count = 0u32;
    {
        let cells = &mut a[..4 * (ns + 1)];
        for (strip, cell) in strips_raw
            .chunks_exact(3)
            .zip(cells[4..].chunks_exact_mut(4))
        {
            let [from, thin_before, wb] = *row::<3>(strip, 0);
            let c = (wb & 255) as usize;
            let w = wb >> 8;
            assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
            let gap = from - x;
            kept += gap;
            before!(from, from + w, c);
            *row_mut::<2>(pairs, count as usize) = [from, (last << 16) | gap];
            count += u32::from(gap != 0);
            widest = widest.max(gap).max(w);
            let k = write[c] as usize;
            let id = last + 1;
            *row_mut::<4>(cell, 0) = [last | ((id + 1) << 16), 0, w, flat_atom(c as u8)];
            *row_mut::<WORDS>(image, k) = [base[c] + thin_before, id | (w << 16)];
            last = id;
            write[c] += 1;
            x = from + w;
        }
    }
    if x < n {
        let gap = n - x;
        kept += gap;
        widest = widest.max(gap);
        *row_mut::<2>(pairs, count as usize) = [n, (last << 16) | gap];
        count += 1;
    }
    before!(n, n + 1, 256);
    assert_eq!(kept, m);
    assert_eq!(last as usize, ns);
    if widest > super::CERTIFIED_WIDTH {
        return None;
    }

    // Positive A initially holds every strip 1..=ns in L-order.
    a[0] = last | (1 << 16);
    a[4 * ns] &= 65535;

    let (mut na, mut nb, mut pb) = (2usize, 1usize, 3usize);
    let (mut pa, mut pn, mut pp) = (0u32, 0u32, 0u32);
    let mut removed = 0u32;

    macro_rules! append {
        ($tail:ident, $prior:ident, $side:expr, $next:expr) => {{
            let id = $next;
            a[$tail] = $prior | (id << 16);
            $prior = ($tail >> 2) as u32;
            $tail = 4 * id as usize + $side;
        }};
    }
    macro_rules! slot {
        ($width:expr, $top:expr) => {{
            last += 1;
            let off = 4 * last as usize;
            a[off..off + 4].copy_from_slice(&[$top, 0, $width, 0]);
        }};
    }

    let pairs_used = &pairs[..2 * count as usize];
    let mut at = 0u32;
    let (mut l, mut r, mut after): (u32, u32, u32);
    macro_rules! advance {
        () => {{
            if at < count {
                let [right, pack] = *row::<2>(pairs_used, at as usize);
                at += 1;
                r = right;
                l = r - (pack & 65535);
                after = pack >> 16;
            } else {
                [l, r, after] = [n + 1, n + 1, 0];
            }
        }};
    }
    advance!();

    macro_rules! g_only {
        ($width:expr) => {{
            let pred = 4 * after as usize;
            let succ = if after as usize == ns { 0 } else { after + 1 };
            let link = after | (succ << 16);
            slot!($width, link);
            a[pred] = (a[pred] & 65535) | (last << 16);
            a[4 * succ as usize] ^= after ^ last;
            append!(nb, pn, 1, last);
        }};
    }
    macro_rules! i_only {
        ($width:expr) => {{
            slot!($width, 0);
            append!(na, pa, 0, last);
            append!(pb, pp, 1, last);
        }};
    }
    macro_rules! common {
        ($width:expr, $possible:expr) => {{
            let cw = $width;
            removed += cw;
            if $possible && na + 1 == nb {
                let joined = a[na + 2] + cw;
                if joined > super::CERTIFIED_WIDTH {
                    return None;
                }
                a[na + 2] = joined;
            } else {
                slot!(cw, 0);
                append!(na, pa, 0, last);
                append!(nb, pn, 1, last);
            }
        }};
    }
    macro_rules! consume {
        ($left:expr, $right:expr) => {{
            let mut b = $left;
            let d = $right;
            while r < d {
                if l == b {
                    common!(r - l, true);
                    b = r;
                } else {
                    g_only!(r - l);
                }
                advance!();
            }
            if d < r {
                if l == b {
                    common!(d - b, true);
                    l = d;
                } else {
                    i_only!(d - b);
                }
            } else {
                if l == b {
                    common!(d - b, true);
                } else if l < b {
                    g_only!(b - l);
                    common!(d - b, false);
                } else {
                    i_only!(l - b);
                    common!(r - l, false);
                }
                advance!();
            }
        }};
    }

    x = 0;
    let mut mass = 0u32;
    for entry in image.chunks_exact_mut(WORDS) {
        let entry = row_mut::<WORDS>(entry, 0);
        let rank = entry[0];
        let wid = entry[1];
        assert!(rank >= x && rank <= m);
        let id = wid & 0xFFFF;
        let w = wid >> 16;
        assert!(id > 0 && id as usize <= ns);
        let end = rank + mass;
        if x < rank {
            widest = widest.max(rank - x);
            consume!(x + mass, end);
        }
        append!(pb, pp, 1, id);
        entry[0] = end;
        mass += w;
        x = rank;
    }
    assert_eq!(mass + m, n);
    if x < m {
        widest = widest.max(m - x);
        consume!(x + mass, n);
    }
    while r <= n {
        g_only!(r - l);
        advance!();
    }
    if widest > super::CERTIFIED_WIDTH {
        return None;
    }

    // Close A and B as negative followed by positive. Clear every
    // temporary sentinel word before passing the arena to elimination.
    assert!(na >= 4 && nb >= 4 && pb >= 4 && (last as usize) < most && removed < n);
    let first_a = a[0] >> 16;
    let first_b = a[3] >> 16;
    a[na] = pa | (first_a << 16);
    a[4 * first_a as usize] |= (na >> 2) as u32;
    a[0] = (a[0] & 65535) | a[2];
    a[nb] = pn | (first_b << 16);
    a[pb] = pp;
    a[4 * first_b as usize + 1] |= (nb >> 2) as u32;
    a[1] |= (pb >> 2) as u32;
    a[2] = 0;
    a[3] = 0;
    let images = Images::<true> {
        records: image,
        strips: strips_raw,
        base: &base,
        m,
        n,
    };
    meta.hits.clear();
    let mut projection = Project {
        images,
        hits: &mut meta.hits,
        queries: 0,
        rows: 0,
    };
    meta.positioned = projection.gather(&meta.first, &active).is_some();
    if !meta.positioned {
        meta.hits.clear();
    }
    Some((last + 1, widest, removed))
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn recover_positions(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    hdr: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
    meta: &mut RleMeta,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && hdr.len() >= RECOVER_WORDS * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = &mut hdr[..RECOVER_WORDS * ns];
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    let mut kept = 0u32;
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
    // during closure. Bottom words are fully patched at closure. Flat atoms always have
    // offsets 0..=255, within `tape_limit`.
    macro_rules! emit {
        ($w:expr, $word:expr, $pending:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, $pending, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }

    // Every crossing closes one stable F slice. Include a strip which
    // crosses the right boundary only if its left edge is strictly below it.
    let mut active = [0u32; 256];
    let mut fb = 0;
    let mut begin = 0;
    let mut next = meta.first[1];
    meta.ret_start[0] = 0;
    macro_rules! before {
        ($from:expr, $stop:expr, $byte:expr) => {
            while next < $stop {
                let end = write[fb] + u32::from($byte == fb && $from < next);
                active[fb] = begin | (end << 16);
                fb += 1;
                meta.ret_start[fb] = kept - $from.saturating_sub(next);
                if fb == 256 {
                    break;
                }
                begin = write[fb];
                next = meta.first.get(fb + 1).copied().unwrap_or(n);
            }
        };
    }
    for strip in strips_raw.chunks_exact(3) {
        let [from, thin_before, wb] = *row::<3>(strip, 0);
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        kept += from - x;
        before!(from, from + w, c);
        if x < from {
            emit!(from - x, 0, 0);
            bottom!(last);
        }
        let k = write[c] as usize;
        emit!(w, flat_atom(c as u8), 0);
        *row_mut::<RECOVER_WORDS>(image, k) = [base[c] + thin_before, last, from, w];
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        kept += n - x;
        emit!(n - x, 0, 0);
        bottom!(last);
    }
    before!(n, n + 1, 256);
    assert_eq!(kept, m);
    let domain_end = last;
    x = 0;
    let mut mass = 0;
    for entry in image.chunks_exact_mut(RECOVER_WORDS) {
        let entry = row_mut::<RECOVER_WORDS>(entry, 0);
        let rank = entry[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit!(rank - x, 0, 0);
            bottom!(last);
        }
        let id = entry[1];
        assert!(id > 0 && id <= domain_end);
        bottom!(id);
        entry[1] = rank + mass;
        mass += entry[3];
        x = rank;
    }
    assert_eq!(mass + m, n);
    if x < m {
        emit!(m - x, 0, 0);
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
    let images = Images::<false> {
        records: image,
        strips: strips_raw,
        base: &base,
        m,
        n,
    };
    meta.hits.clear();
    let mut projection = Project {
        images,
        hits: &mut meta.hits,
        queries: 0,
        rows: 0,
    };
    meta.positioned = projection.gather(&meta.first, &active).is_some();
    if !meta.positioned {
        meta.hits.clear();
    }
    (last + 1, widest)
}
