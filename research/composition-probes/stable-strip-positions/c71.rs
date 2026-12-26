    // Keep the complete domain. Reserve a pair per possible G in the
    // initialized tail. The largest L prefix is 1+s+(s+1) cells.
    let grant = a.len() - 2 * (ns + 1);
    let (a, witnesses) = a.split_at_mut(grant);
    let guide = witnesses.as_chunks_mut::<2>().0;
    let mut count = 0;
    macro_rules! witness {
        ($end:expr, $width:expr) => {{
            // An original width above the certification limit is rejected
            // before any packed width is consulted.
            guide[count] = [$end, last | (($width) << 16)];
            count += 1;
        }};
    }
    // L_ORDER
    let domain_end = last;
    if count < 3
        || widest > super::CERTIFIED_WIDTH
        || grant < 4 * (domain_end as usize + ns + 2)
    {
        return None;
    }
    // Exclude the outer G. An internal G has an S to each side on A
    // and both neighbours available on B before the first possible hit.
    let limit = count - 1;
    guide[limit] = [u32::MAX, 0];
    let mut q = 1usize;
    let mut mass = 0;
    x = 0;
    macro_rules! install {
        ($item:expr, $rank:expr) => {{
            let id = $item[1];
            assert!(id > 0 && id <= domain_end);
            bottom!(id);
            $item[1] = $rank + mass;
            mass += $item[3];
            x = $rank;
        }};
    }
    macro_rules! splice {
        ($first:expr, $final:expr, $span:expr) => {{
            let w = $span;
            if w > super::CERTIFIED_WIDTH {
                return None;
            }
            // The predecessor may be a C from a preceding run.
            let pred = a[4 * $first as usize + 1] & 65535;
            let succ = a[4 * $final as usize + 1] >> 16;
            let b = pred | (succ << 16);
            // Keep the original widest. Coalescing two negative
            // occurrences cannot change the original spiral decision.
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, b, w, 0]);
            last = id;
            let left = 4 * pred as usize + 1;
            let right = 4 * succ as usize + 1;
            a[left] = (a[left] & 65535) | (id << 16);
            a[right] = (a[right] & !65535) | id;
            removed += w;
        }};
    }
    let mut iter = image.iter_mut();
    'image: while let Some(mut entry) = iter.next() {
        let mut rank = entry[0];
        assert!(rank >= x && rank <= m);
        if x < rank {
            let [mut end, mut packed] = guide[q];
            let mut y = rank + mass;
            if (y == end) & (rank - x == packed >> 16) {
                let start = x;
                let first = packed & 65535;
                loop {
                    let last_g = packed & 65535;
                    let at = 4 * last_g as usize;
                    // Its two neighbours are still installed. An earlier
                    // retirement can only have touched the other halves.
                    a[at - 4] += 1 << 16;
                    a[at + 4] -= 1;
                    q += 1;
                    install!(entry, rank);
                    // Find the next positive gap. Every S appears on
                    // positive B exactly once, including all zero gaps.
                    loop {
                        let Some(next) = iter.next() else {
                            splice!(first, last_g, x - start);
                            break 'image;
                        };
                        entry = next;
                        rank = entry[0];
                        assert!(rank >= x && rank <= m);
                        if x < rank {
                            break;
                        }
                        install!(entry, rank);
                    }
                    [end, packed] = guide[q];
                    y = rank + mass;
                    if (y != end) | (rank - x != packed >> 16) {
                        splice!(first, last_g, x - start);
                        break;
                    }
                }
            }
            // A single ordinary miss, including one closing a run.
            q = (q + usize::from(end <= y) + usize::from(end < y)).min(limit);
            emit!(rank - x, 0, 0);
            bottom!(last);
        }
        install!(entry, rank);
    }
    assert_eq!(mass + m, n);
    if x < m {
        emit!(m - x, 0, 0);
        bottom!(last);
    }
    if widest > super::CERTIFIED_WIDTH {
        return None;
    }
    // CLOSE
    // PROJECTED_LISTS
