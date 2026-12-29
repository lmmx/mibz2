// Safe-only audit before giving a non-stock arena to the unchanged BM8.
// Recompute the physical seam and its order using binary search at each
// image, independently of the rolling pointer, redirects and stitch code.
fn check_stitched(
    a: &[u32],
    last: usize,
    tape: &super::FlatSlice<'_>,
    m: u32,
    residual: u32,
    ns: usize,
    drops: &[u32],
    strips: &[u32],
    image: &[u32],
) {
    let mut ids: Vec<usize> = (0..ns).collect();
    ids.sort_by_key(|&i| strips[3 * i + 2] & 255);
    let mut next = vec![None; ns];
    let mut prev = vec![None; ns];
    let mut dead = vec![];
    for (rec, &y) in image.chunks_exact(4).zip(&ids) {
        assert_eq!(rec[2], strips[3 * y]);
        let mut l = 0;
        let mut h = ns;
        while l < h {
            let md = (l + h) / 2;
            if strips[3 * md] < rec[1] {
                l = md + 1;
            } else {
                h = md;
            }
        }
        if l < ns && strips[3 * l] == rec[1] && strips[3 * l + 2] >> 8 == rec[3] {
            assert!(next[y].replace(l).is_none());
            assert!(prev[l].replace(y).is_none());
            dead.push(l as u32 + 1);
        }
    }
    assert_eq!(dead, drops);
    let mut seen = [vec![false; last + 1], vec![false; last + 1]];
    let mut seq = [vec![], vec![]];
    for node in a[..4 * (last + 1)].chunks_exact(4) {
        for &z in &node[..2] {
            assert!((z as u16 as usize) <= last && ((z >> 16) as usize) <= last);
        }
        assert!(((node[3] & super::FLAT_MASK) as usize) <= tape.limit);
    }
    assert!(tape.stop <= tape.limit && tape.v.len() >= tape.limit + 32);
    for side in 0..2 {
        let mut x = 0;
        let mut sum = 0u32;
        loop {
            let u = (a[4 * x + side] >> 16) as usize;
            assert_eq!(a[4 * u + side] as u16 as usize, x);
            if u == 0 {
                break;
            }
            assert!(!std::mem::replace(&mut seen[side][u], true));
            let size = a[4 * u + 2];
            assert!((1..=32768).contains(&size));
            sum += size;
            if u <= ns {
                assert!(sum > m);
                seq[side].push(u - 1);
            }
            x = u;
        }
        assert_eq!(sum, m + residual);
    }
    assert_eq!(seen[0], seen[1]);
    let mut a_order = vec![];
    for y in 0..ns {
        if prev[y].is_some() {
            continue;
        }
        let mut x = y;
        let mut bytes = vec![];
        loop {
            bytes.push(strips[3 * x + 2] as u8);
            if let Some(k) = next[x] {
                x = k;
            } else {
                break;
            }
            assert!(bytes.len() <= ns);
        }
        bytes.reverse();
        let (p, k) = tape.get(a[4 * (y + 1) + 3]);
        assert_eq!(bytes, tape.v[p..p + k]);
        a_order.push(y);
    }
    let mut b_order = vec![];
    for mut x in ids {
        if next[x].is_some() {
            continue;
        }
        while let Some(y) = prev[x] {
            x = y;
        }
        b_order.push(x);
    }
    assert_eq!(seq[0], a_order);
    assert_eq!(seq[1], b_order);
}
