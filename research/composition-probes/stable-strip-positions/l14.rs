// L14. Dense domain followed by one positive-I range per byte. All
// addresses in the span, including unused slots, satisfy invariant I.
#[derive(Clone, Copy, Default)]
struct Local {
    t: u32,
    cursor: u32,
    head: u32,
    tail: u32,
    end: u32,
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn local_nodes(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips: &[u32],
    a: &mut [u32],
    tape_limit: usize,
    #[cfg(feature = "program-ranks")] mut starts: Option<Starts<'_>>,
) -> (u32, u32, u32) {
    assert!(ns <= 21844 && strips.len() == 3 * ns && m > 0 && tape_limit >= 255);
    let span = 3 * ns + 3;
    let (a, _) = a[..4 * span].as_chunks_mut::<4>();
    let base = 2 * ns as u32 + 2;
    let end = span as u32 - 1;
    let mut local = [Local::default(); 256];
    let mut stop = base;
    for (v, &count) in local.iter_mut().zip(thick) {
        assert!(count <= end - stop);
        v.cursor = stop;
        stop += count;
        v.end = stop;
    }
    assert!(stop == end);
    a[0] = [0; 4];
    let (mut x, mut last, mut widest) = (0u32, 0u32, 0u32);
    let (mut prev, mut g) = (0u32, 0u32);
    #[cfg(feature = "program-ranks")]
    let mut kept = 0u32;
    for sw in strips.chunks_exact(3) {
        let from = sw[0];
        let t = sw[1];
        let w = sw[2] >> 8;
        let c = (sw[2] & 255) as usize;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        let gap = from - x;
        #[cfg(feature = "program-ranks")]
        {
            kept += gap;
            if let Some(s) = starts.as_mut() {
                s.before(from, w, kept);
            }
        }
        // A missing G is overwritten by S. The pending G's bottom
        // link is overwritten on the next iteration or closed below.
        let h = last + 1;
        a[h as usize] = [last | ((h + 1) << 16), 0, gap, 0];
        a[g as usize][1] = prev | (h << 16);
        prev = if gap > 0 { g } else { prev };
        g = if gap > 0 { h } else { g };
        let s = h + u32::from(gap > 0);
        // The next positive I on this byte has a known address.
        // A non-advancing write can never join either list.
        let v = &mut local[c];
        let i = v.cursor;
        assert!(i < v.end && t >= v.t);
        let d = t - v.t;
        let old = v.tail;
        a[i as usize] = [(i - 1) | ((i + 1) << 16), old | (s << 16), d, 0];
        let next = if d == 0 { s } else { i };
        let back = if d == 0 { old } else { i };
        a[s as usize] = [(s - 1) | ((s + 1) << 16), back, w, flat_atom(c as u8)];
        if old == 0 {
            v.head = next;
        } else {
            a[old as usize][1] |= next << 16;
        }
        v.t = t;
        v.tail = s;
        v.cursor = i + u32::from(d > 0);
        widest = widest.max(gap).max(w).max(d);
        x = from + w;
        last = s;
    }
    if x < n {
        #[cfg(feature = "program-ranks")]
        {
            kept += n - x;
        }
        last += 1;
        a[last as usize] = [last - 1, 0, n - x, 0];
        a[g as usize][1] = prev | (last << 16);
        (prev, g) = (g, last);
        widest = widest.max(n - x);
    }
    #[cfg(feature = "program-ranks")]
    if let Some(s) = starts.as_mut() {
        assert_eq!(kept, m);
        s.before(n, 1, kept);
        s.to[256] = m;
    }
    assert!(last < base && g != 0);
    a[g as usize][1] = prev;
    a[last as usize][0] &= 65535;
    a[last as usize + 1..base as usize].fill([0; 4]);
    let mut count = last + 1;
    let mut lo = base;
    let (mut top, mut bottom, mut carry) = (0u32, g, 0u32);
    macro_rules! join {
        ($side:expr, $left:expr, $right:expr) => {{
            let (l, r): (u32, u32) = ($left, $right);
            let p = &mut a[l as usize][$side];
            *p = (*p & 65535) | (r << 16);
            let p = &mut a[r as usize][$side];
            *p = (*p & !65535) | l;
        }};
    }
    for (v, &total) in local.iter().zip(thin) {
        assert!(v.t <= total);
        let mut free = v.cursor;
        if v.head != 0 {
            if carry != 0 {
                if v.head >= base {
                    // Existing first I absorbs every thin-only byte.
                    let w = &mut a[v.head as usize][2];
                    *w = w.checked_add(carry).unwrap();
                    widest = widest.max(*w);
                } else {
                    // No I at the first S leaves at least one free slot.
                    assert!(free < v.end);
                    a[free as usize] = [0, 0, carry, 0];
                    widest = widest.max(carry);
                    join!(0, top, free);
                    join!(1, bottom, free);
                    top = free;
                    bottom = free;
                    free += 1;
                }
            }
            if lo < v.cursor {
                join!(0, top, lo);
                top = v.cursor - 1;
            }
            join!(1, bottom, v.head);
            bottom = v.tail;
            carry = 0;
        }
        carry = carry.checked_add(total - v.t).unwrap();
        count += free - lo;
        a[free as usize..v.end as usize].fill([0; 4]);
        lo = v.end;
    }
    a[end as usize] = [0, 0, carry, 0];
    if carry != 0 {
        join!(0, top, end);
        join!(1, bottom, end);
        top = end;
        bottom = end;
        count += 1;
        widest = widest.max(carry);
    }
    assert!(top != 0 && count <= span as u32);
    join!(0, top, 1);
    join!(0, last, 0);
    join!(1, bottom, 0);
    (count, widest, span as u32)
}
