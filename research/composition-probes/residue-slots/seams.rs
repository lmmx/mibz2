    // Additional property check, not a replacement for the initial count gate.
    // Construct exactly r charges for each of two letters, plus two strips
    // contributing a multiple of 32. Thus r is the exact maximum reservation.
    for r in [32767usize,32768,32769,65534,65535,65536,65537] {
        for width in [32usize,64,224,256,288,65536] {
            b.syms.clear();
            b.syms.bytes.resize(2*r,2);
            for mut n in [width, 890_000usize.saturating_sub(width+2*r)& !31] {
                b.syms.bytes.push(2);
                while n>1 {
                    b.syms.bytes.push((n&1) as u8);
                    n >>= 1;
                }
            }
            for mark in [0,r,2*r-1,2*r,2*r+1] {
                b.orig_ptr = mark as u32;
                let mut witness = runs::Runs::default();
                let actual = runs::ordinal_front(&b,&mut witness,k);
                assert_eq!(witness.ord.sums.iter().map(|x| x >> 8).max(), Some(r as u32));
                assert_eq!(actual.is_some(), r<65536 || !NARROW,"r={r} w={width}");
                pair(&b);
            }
        }
    }
