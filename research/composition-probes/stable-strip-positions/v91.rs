    // Only committed I reach the merge. The last S in the preceding
    // occupied byte ends at z. A gap can span several empty bytes.
    let mut z = 0;
    let mut start = 0usize;
    for c in 0..256 {
        let lo = start;
        start = write[c] as usize;
        if start == lo { continue; }
        let d = tickets[lo][0].checked_sub(z)?;
        if d > super::CERTIFIED_WIDTH { return None; }
        widest = widest.max(d);
        tickets[lo][1] = ((lo as u32) << 16) | d;
        let first = lo + usize::from(d == 0);
        let end = offered[c] as usize;
        for &[right, packed] in &tickets[first..end] {
            // VISIT_CHECK
            before_i = packed >> 16;
            consume!(right - (packed & 65535), right);
        }
        z = y[c] + prev_t[c];
    }
