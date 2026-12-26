    // The high 2(s+1) words hold s+1 checked pairs. Reading the
    // qth G leaves space for 2s+2+q cells before the next pair:
    // 4(2s+2+q) <= 10(s+1)+2q for 0 <= q <= s+1.
    macro_rules! advance {
        () => {{
            if at < stop {
                let [right, pack] = a.as_chunks::<2>().0[at];
                at += 1;
                r = right;
                l = r - (pack & 65535);
                after = pack >> 16;
            } else {
                [l, r, after] = [n + 1, n + 1, 0];
            }
        }};
    }
