    // Only nonempty gaps enter the committed prefix. For p preceding
    // strips the right end is X[p], the left end is the end of S[p-1].
    // A separate trailing G may be the only positive one.
    macro_rules! advance {
        () => {{
            if at < count {
                after = offered[at];
                at += 1;
                let p = after as usize;
                r = raw[p][0];
                l = if p == 0 {
                    0
                } else {
                    let [from, _, wb] = raw[p - 1];
                    from + (wb >> 8)
                };
            } else if trailing < n {
                [l, r, after] = [trailing, n, ns as u32];
                trailing = n;
            } else {
                [l, r, after] = [n + 1, n + 1, 0];
            }
        }};
    }
