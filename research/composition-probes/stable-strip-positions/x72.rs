    // Three words per possible positive G at the high end of the arena.
    // Before the first descriptor there are at least 2s+2 full cells.
    // After q consumed G, at most 1+s+(s+1)+q cells have been written.
    // 4*(2s+2+q) <= 9*(s+1)+3q for 0<=q<=s+1. The remaining
    // descriptors therefore never overlap a write to an earlier node.
    let guide = 4 * most - 3 * (ns + 1);
    let mut stop = guide;
    macro_rules! descriptor {
        ($right:expr) => {{
            let end = $right;
            widest = widest.max(end - x);
            a[stop..stop + 3].copy_from_slice(&[x, end, last]);
            stop += 3;
        }};
    }
    // L_ORDER
    assert!(last as usize == ns && guide < stop && stop <= 4 * most);
    if widest > super::CERTIFIED_WIDTH {
        return None;
    }
    // The positive A list initially contains every S in L order. Inserting
    // a remaining G after p (possibly zero) works at either end.
    a[0] = last | (1 << 16);
    a[4 * ns] &= 65535;
    // Negative A, negative B and positive B accumulate independently.
    // The temporary heads are sentinel words 2, 1 and 3. A word index
    // shifted right by two gives the preceding node id, even at a head.
    let (mut na, mut nb, mut pb) = (2usize, 1usize, 3usize);
    let (mut pa, mut pn, mut pp) = (0u32, 0u32, 0u32);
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
    let mut at = guide + 3;
    let [mut l, mut r, mut after] = [a[guide], a[guide + 1], a[guide + 2]];
    macro_rules! advance {
        () => {{
            if at < stop {
                [l, r, after] = [a[at], a[at + 1], a[at + 2]];
                at += 3;
            } else {
                [l, r, after] = [n + 1, n + 1, 0];
            }
        }};
    }
    macro_rules! g_only {
        ($width:expr) => {{
            let pred = 4 * after as usize;
            let succ = a[pred] >> 16;
            let link = after | (succ << 16);
            slot!($width, link);
            a[pred] = (a[pred] & 65535) | (last << 16);
            a[4 * succ as usize] = (a[4 * succ as usize] & !65535) | last;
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
            let w = $width;
            removed += w;
            if $possible && na + 1 == nb {
                let joined = a[na + 2] + w;
                if joined > super::CERTIFIED_WIDTH {
                    return None;
                }
                a[na + 2] = joined;
            } else {
                slot!(w, 0);
                append!(na, pa, 0, last);
                append!(nb, pn, 1, last);
            }
        }};
    }
    // An unequal end consumes only the earlier gap. A common start
    // trims the other side. Equal ends consume both gaps, with at
    // most one left excess. Every new id has a distinct consumed gap.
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
    let mut mass = 0;
    for entry in image.iter_mut() {
        let rank = entry[0];
        assert!(rank >= x && rank <= m);
        let end = rank + mass;
        if x < rank {
            widest = widest.max(rank - x);
            consume!(x + mass, end);
        }
        let id = entry[1];
        assert!(id > 0 && id as usize <= ns);
        append!(pb, pp, 1, id);
        entry[1] = end;
        mass += entry[3];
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
    // PROJECTED_LISTS
