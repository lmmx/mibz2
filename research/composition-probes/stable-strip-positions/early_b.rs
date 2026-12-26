    // The F ordinal k+1 names each S. The high 3(s+1) words of the
    // old grant hold G as in X72, but now each ticket carries the A
    // link. Positive B and A occupy the two real sentinel words.
    let guide = 9 * (ns + 1);
    let (domain, gs) = a[..4 * most].split_at_mut(guide);
    let cells = domain[..4 * (ns + 1)].as_chunks_mut::<4>().0;
    let gs = gs.as_chunks_mut::<3>().0;
    let raw = strips_raw.as_chunks::<3>().0;
    let mut count = 0usize;
    let mut offered = write;
    let mut y = meta.first;
    const UNSEEN: u32 = 1 << 30;
    let mut prev_t = [UNSEEN; 256];
    let mut prior = 0u32;
    // INITIAL_CHECK
    for (j, &[from, t, wb]) in raw.iter().enumerate() {
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        let gap = from - x;
        kept += gap;
        before!(from, from + w, c);
        let k = write[c];
        let id = k + 1;
        gs[count] = [from, gap, last | (id << 16)];
        count += usize::from(gap != 0);
        cells[last as usize][0] = prior | (id << 16);
        cells[id as usize] = [0, k | ((id + 1) << 16), w, flat_atom(c as u8)];
        prior = last;
        last = id;
        // Y uses the earlier total thick width of this byte.
        let right = y[c] + t;
        image[k as usize] = [right, j as u32];
        let old = prev_t[c];
        let d = t.checked_sub(old & !UNSEEN)?;
        // Write one tentative position per S. The first always advances.
        // k and d are only unpacked after the full width guard.
        tickets[offered[c] as usize] = [right, (k << 16) | d];
        offered[c] += u32::from(old != t);
        widest = widest.max(w).max(gap).max(d);
        y[c] += w;
        prev_t[c] = t;
        write[c] = id;
        x = from + w;
    }
    if x < n {
        kept += n - x;
        widest = widest.max(n - x);
        gs[count] = [n, n - x, last];
        count += 1;
    }
    before!(n, n + 1, 256);
    assert_eq!(kept, m);
    assert_eq!(write[255] as usize, ns);
    assert!(count > 0 && count <= ns + 1);
    if widest > super::CERTIFIED_WIDTH { return None; }
    cells[last as usize][0] = prior;
    cells[ns][1] &= 65535;
    cells[0][0] |= last;
    cells[0][1] = ns as u32 | (1 << 16);
    last = ns as u32;
    // Initially na+1 and nb must be distinct. Both temporary heads have
    // a zero node id. Real tails become adjacent exactly on a common C.
    let (mut na, mut nb) = (3usize, 2usize);
    let (mut pa, mut pn) = (0u32, 0u32);
    let mut at = guide + 3;
    let stop = guide + 3 * count;
    let [mut r, first_width, mut edge] = [a[guide], a[guide + 1], a[guide + 2]];
    let mut l = r - first_width;
    let mut before_i: u32;
