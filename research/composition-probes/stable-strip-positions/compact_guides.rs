    // Position on L is the positive A name. The initial A predecessor of
    // S is the preceding ordinal. A later G can be inserted between them.
    let raw = strips_raw.as_chunks::<3>().0;
    let mut count = 0usize;
    // RESERVE
    let cells = domain[..4 * (ns + 1)].as_chunks_mut::<4>().0;
    for (&[from, thin_before, wb], cell) in raw.iter().zip(&mut cells[1..]) {
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        let gap = from - x;
        kept += gap;
        before!(from, from + w, c);
        // One candidate per strip, at most one advance. The candidate
        // over a zero gap is overwritten at the next iteration.
        // OFFER
        count += usize::from(gap != 0);
        widest = widest.max(gap).max(w);
        let k = write[c] as usize;
        let id = last + 1;
        *cell = [last | ((id + 1) << 16), 0, w, flat_atom(c as u8)];
        image[k] = [base[c] + thin_before, id, from, w];
        last = id;
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        kept += n - x;
        widest = widest.max(n - x);
        // TAIL
    }
    before!(n, n + 1, 256);
    assert_eq!(kept, m);
    assert_eq!(last as usize, ns);
    if widest > super::CERTIFIED_WIDTH {
        return None;
    }
    // PREPARE
