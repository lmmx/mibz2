    // Descending seams give the address of the next live byte, even
    // across arbitrarily many empty slices. The tail needs no slot.
    let endpoint = |k: usize| {
        let [pos, ord] = image[k];
        pos + (raw[ord as usize][2] >> 8)
    };
    let z = endpoint(ns - 1);
    let mut next_live = ns;
    let mut high = ns;
    for c in (0..256).rev() {
        let lo = if c == 0 { 0 } else { write[c - 1] as usize };
        if lo == high { continue; }
        let left = if lo == 0 { 0 } else { endpoint(lo - 1) };
        let d = tickets[lo][0].checked_sub(left)?;
        if d > super::CERTIFIED_WIDTH { return None; }
        widest = widest.max(d);
        let end = offered[c] as usize;
        if end < high {
            // MARK_CHECK
            tickets[end] = [next_live as u32, 0];
        }
        let first = lo + usize::from(d == 0);
        if first < end { next_live = first; }
        if d == 0 {
            // FIRST_MARK_CHECK
            tickets[lo] = [next_live as u32, 0];
        } else {
            tickets[lo][1] = ((lo as u32) << 16) | d;
        }
        high = lo;
    }
    let mut cursor = 0usize;
    while cursor < ns {
        let [right, packed] = tickets[cursor];
        if packed == 0 {
            // JUMP_CHECK
            debug_assert!(right as usize > cursor && right as usize <= ns);
            cursor = right as usize;
            continue;
        }
        // VISIT_CHECK
        before_i = packed >> 16;
        consume!(right - (packed & 65535), right);
        cursor += 1;
    }
