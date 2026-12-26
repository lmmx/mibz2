// Z3. Same live arena as rank_nodes_from_edges. Inactive candidates
// are overwritten before admission or lie above the checked node bound.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn provisional_nodes(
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
    let (a, _) = a.as_chunks_mut::<4>();
    let (image, _) = image[..2 * ns].as_chunks_mut::<2>();
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    #[cfg(feature = "program-ranks")]
    let mut kept = 0u32;
    a[0] = [0; 4];
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let c = (sw[2] & 255) as usize;
        let w = sw[2] >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        let gap = from - x;
        #[cfg(feature = "program-ranks")]
        {
            kept += gap;
            if let Some(s) = starts.as_mut() {
                s.before(from, w, kept);
            }
        }
        // tail stays pending on a zero gap. Its next write will repair
        // the provisional bottom link before either list can be read.
        let candidate = last + 1;
        a[candidate as usize] = [last | ((candidate + 1) << 16), 0, gap, 0];
        a[tail as usize][1] = prev | (candidate << 16);
        prev = if gap > 0 { tail } else { prev };
        tail = if gap > 0 { candidate } else { tail };
        let s = candidate + u32::from(gap > 0);
        a[s as usize] = [(s - 1) | ((s + 1) << 16), 0, w, flat_atom(c as u8)];
        last = s;
        widest = widest.max(gap).max(w);
        image[write[c] as usize] = [base[c] + sw[1], s];
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        #[cfg(feature = "program-ranks")]
        {
            kept += n - x;
        }
        last += 1;
        a[last as usize] = [(last - 1) | ((last + 1) << 16), 0, n - x, 0];
        widest = widest.max(n - x);
        a[tail as usize][1] = prev | (last << 16);
        (prev, tail) = (tail, last);
    }
    #[cfg(feature = "program-ranks")]
    if let Some(s) = starts.as_mut() {
        s.before(n, 1, kept);
        s.to[256] = m;
    }
    let domain_end = last;
    x = 0;
    for &[rank, s] in image.iter() {
        assert!(rank >= x && rank <= m && s > 0 && s <= domain_end);
        let gap = rank - x;
        // The successor S is certain. Finalise the pending bottom tail
        // and (if admitted) I now. Pend S with the correct predecessor.
        let candidate = last + 1;
        a[candidate as usize] = [last | ((candidate + 1) << 16), tail | (s << 16), gap, 0];
        let next = if gap > 0 { candidate } else { s };
        a[tail as usize][1] = prev | (next << 16);
        prev = if gap > 0 { candidate } else { tail };
        tail = s;
        last += u32::from(gap > 0);
        widest = widest.max(gap);
        x = rank;
    }
    if x < m {
        last += 1;
        a[last as usize] = [(last - 1) | ((last + 1) << 16), 0, m - x, 0];
        widest = widest.max(m - x);
        a[tail as usize][1] = prev | (last << 16);
        (prev, tail) = (tail, last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    // Top is I then domain, bottom is G then image. All live links
    // name a live node, all words start in the checked 256-byte prefix.
    a[0][0] = domain_end | ((domain_end + 1) << 16);
    a[(domain_end + 1) as usize][0] &= !0xffff;
    a[last as usize][0] = (a[last as usize][0] & 0xffff) | (1 << 16);
    a[1][0] |= last;
    a[domain_end as usize][0] &= 0xffff;
    a[tail as usize][1] = prev;
    a[0][1] |= tail;
    (last + 1, widest)
}
