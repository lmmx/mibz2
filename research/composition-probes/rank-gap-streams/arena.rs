// Safe narrow builder for src/open/endpoint/out_scratch_flat.rs.
// Emit domain nodes consecutively starting at 1. Append image terminals in
// consecutive order. Rotating these ranges gives the complete top list.
// On the bottom, write both neighbours of the previous node in one store.
#[inline(always)]
fn rank_nodes(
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
