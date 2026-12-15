    let t = &mut f.ord;
    t.events.clear();
    t.events.reserve(m + 1);
    let dest = t.events.spare_capacity_mut();
    let mut cnt: [u32; 256] = std::array::from_fn(|i| i as u32);
    let (mut used, mut pos) = (0usize, 0u64);
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let a = c as u8 as usize;
            // A valid q < 900000 fits under the tag 0xf. During
            // malformed input a temporary counter can wrap. It is never
            // an address, and rejected before any consumer can read it.
            let event = if total <= 16 {
                let here = cnt[a];
                cnt[a] = here.wrapping_add((total as u32) << 12);
                here | ((total as u32 - 1) << 8)
            } else {
                if total > 900_000 { return None; }
                0xf0000000 | ((total as u32) << 8) | a as u32
            };
            dest[used].write(event);
            used += 1;
            pos += total;
        }};
    }
