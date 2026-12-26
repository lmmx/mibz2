    let tail = n.checked_sub(z)?;
    if tail > 0 {
        if tail > super::CERTIFIED_WIDTH { return None; }
        widest = widest.max(tail);
        before_i = ns as u32;
        consume!(z, n);
    }
    while r <= n {
        g_only!(r - l);
        advance!();
    }
    // CHECK_QUEUE
    assert!(na >= 4 && nb >= 4 && (last as usize) < most && removed < n);
    let first_a = a[0] >> 16;
    let first_b = a[1] >> 16;
    a[na] = pa | (first_a << 16);
    a[nb] = pn | (first_b << 16);
    a[4 * first_a as usize] |= (na >> 2) as u32;
    a[4 * first_b as usize + 1] |= (nb >> 2) as u32;
    a[0] = (a[0] & 65535) | a[3];
    a[1] = (a[1] & 65535) | a[2];
    a[2] = 0;
    a[3] = 0;
