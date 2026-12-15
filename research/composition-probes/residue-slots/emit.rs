    let t = &mut f.ord;
    t.events.clear();
    t.events.reserve(m + 1);
    let dest = t.events.spare_capacity_mut();
    // Eight low bits carry the letter. One unit of rank is 256.
    let mut cnt: [u32; 256] = std::array::from_fn(|i| i as u32);
    let (mut used, mut pos) = (0usize, 0u64);
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if $span > 22 || total > 900_000 {return None;}
            let a = c as u8 as usize;
            let here = cnt[a];
            // A malformed block may wrap. Reject by total length
            // before an event or its sums can be used.
            cnt[a] = here.wrapping_add(((total as u32) & 31) << 8);
            dest[used].write((total << 32) | here as u64);
            used += 1;
            pos += total;
        }};
    }
