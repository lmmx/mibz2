    // A previously inserted gap may have changed the predecessor's low
    // half. The successor still knows the old predecessor. The count of
    // consumed G pays for the prefix on every slot write, as in X72.
    macro_rules! advance {
        () => {{
            if at < stop {
                [r, l, edge] = [a[at], a[at + 1], a[at + 2]];
                l = r - l;
                at += 3;
            } else {
                [l, r, edge] = [n + 1, n + 1, 0];
            }
        }};
    }
    macro_rules! insert_at {
        ($link:expr, $side:expr) => {{
            let link = $link;
            let prev = link & 65535;
            let next = link >> 16;
            let p = 4 * prev as usize + $side;
            let q = 4 * next as usize + $side;
            debug_assert_eq!(a[p] >> 16, next);
            debug_assert_eq!(a[q] & 65535, prev);
            a[p] = (a[p] & 65535) | (last << 16);
            a[q] ^= prev ^ last;
        }};
    }
    macro_rules! g_only {
        ($width:expr) => {{
            slot!($width, edge);
            insert_at!(edge, 0);
            append!(nb, pn, 1, last);
        }};
    }
    macro_rules! i_only {
        ($width:expr) => {{
            let succ = if before_i as usize == ns { 0 } else { before_i + 1 };
            let link = before_i | (succ << 16);
            slot!($width, 0);
            a[4 * last as usize + 1] = link;
            insert_at!(link, 1);
            append!(na, pa, 0, last);
        }};
    }
