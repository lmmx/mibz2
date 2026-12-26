// L17. The next domain node is immediately after the current G? S I?
// group. Only the final group needs a repair. Both lists are complete
// before the narrow loop can read any link.
#[derive(Clone, Copy, Default)]
struct Local {
    t: u32,
    image: u32,
    s: u32,
    head: u32,
    tail: u32,
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn local_nodes(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    _thick: &[u32; 256],
    strips: &[u32],
    a: &mut [u32],
    tape_limit: usize,
    #[cfg(feature = "program-ranks")] mut starts: Option<Starts<'_>>,
) -> (u32, u32, u32) {
    assert!(ns <= 21844 && strips.len() == 3 * ns && m > 0 && tape_limit >= 255);
    let (a, _) = a[..4 * (3 * ns + 3)].as_chunks_mut::<4>();
    let mut local = [Local::default(); 256];
    a[0] = [0; 4];
    let (mut x, mut last, mut widest) = (0u32, 0u32, 0u32);
    let (mut domain, mut prev, mut g) = (0u32, 0u32, 0u32);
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
        let h = last + 1;
        a[h as usize] = [domain | ((h + 1) << 16), 0, gap, 0];
        a[g as usize][1] = prev | (h << 16);
        prev = if gap > 0 { g } else { prev };
        g = if gap > 0 { h } else { g };
        let back = if gap > 0 { h } else { domain };
        let s = h + u32::from(gap > 0);

        let v = &mut local[c];
        assert!(v.t <= t);
        let d = t - v.t;
        let old = v.s;
        let (front, pred) = if d > 0 {
            let i = s + 1;
            // Positive t is exactly the sum of earlier local I widths.
            // This cell cannot occur twice on either chain.
            if v.t == 0 {
                v.head = i;
            } else {
                a[v.tail as usize][0] |= i << 16;
            }
            a[i as usize] = [v.tail, old | (s << 16), d, 0];
            v.tail = i;
            (i, i)
        } else {
            (s, old)
        };
        if old == 0 {
            v.image = front;
        } else {
            a[old as usize][1] |= front << 16;
        }
        // front is also the last id issued. Its successor in memory
        // is always the next domain entry, unless this is the end.
        last = front;
        a[s as usize] = [back | ((last + 1) << 16), pred, w, flat_atom(c as u8)];
        domain = s;
        v.t = t;
        v.s = s;
        widest = widest.max(gap).max(w).max(d);
        x = from + w;
    }
    if x < n {
        #[cfg(feature = "program-ranks")]
        {
            kept += n - x;
        }
        last += 1;
        a[last as usize] = [domain, 0, n - x, 0];
        a[g as usize][1] = prev | (last << 16);
        (prev, g) = (g, last);
        domain = last;
        widest = widest.max(n - x);
    }
    #[cfg(feature = "program-ranks")]
    if let Some(s) = starts.as_mut() {
        assert_eq!(kept, m);
        s.before(n, 1, kept);
        s.to[256] = m;
    }
    assert!(domain != 0 && g != 0);
    a[g as usize][1] = prev;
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
        if v.image != 0 {
            if carry != 0 {
                if v.image == v.head {
                    let w = &mut a[v.head as usize][2];
                    *w = w.checked_add(carry).unwrap();
                    widest = widest.max(*w);
                } else {
                    // At least one of this byte's S had no I on issue.
                    last += 1;
                    a[last as usize] = [0, 0, carry, 0];
                    widest = widest.max(carry);
                    join!(0, top, last);
                    join!(1, bottom, last);
                    top = last;
                    bottom = last;
                }
            }
            if v.head != 0 {
                join!(0, top, v.head);
                top = v.tail;
            }
            join!(1, bottom, v.image);
            bottom = v.s;
            carry = 0;
        }
        carry = carry.checked_add(total - v.t).unwrap();
    }
    if carry > 0 {
        last += 1;
        a[last as usize] = [0, 0, carry, 0];
        join!(0, top, last);
        join!(1, bottom, last);
        top = last;
        bottom = last;
        widest = widest.max(carry);
    }
    assert!(top != 0 && (last as usize) < a.len());
    join!(0, top, 1);
    join!(0, domain, 0);
    join!(1, bottom, 0);
    (last + 1, widest, last + 1)
}
