// Same narrow emission order as retained::rank_nodes_from_edges.
// Store ranks in the original 5s header. No access to the tape here.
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
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && hdr.len() >= WORDS * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = hdr[..WORDS * ns].as_chunks_mut::<WORDS>().0;
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    let mut kept = 0u32;
    a[..4].fill(0);
    // LINKS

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
    let raw = strips_raw.as_chunks::<3>().0;
    for (ordinal, &[from, thin_before, wb]) in raw.iter().enumerate() {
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
        // SCATTER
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
    for entry in image.iter_mut() {
        let rank = entry[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit!(rank - x, 0, 0);
            bottom!(last);
        }
        let id = entry[1];
        assert!(id > 0 && id <= domain_end);
        bottom!(id);
        // INSTALL
        x = rank;
    }
    assert_eq!(mass + m, n);
    // CLOSE
    let images = Images {
        records: image,
        m,
        n,
        // BORROW
    };
    meta.hits.clear();
    let mut projection = Project {
        images,
        hits: &mut meta.hits,
        queries: 0,
        rows: 0,
    };
    meta.positioned = projection.gather(&meta.first, &active).is_some();
    // COUNTERS
    if !meta.positioned {
        meta.hits.clear();
    }
    (last + 1, widest)
}
