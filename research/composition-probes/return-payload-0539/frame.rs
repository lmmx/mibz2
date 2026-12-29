#[inline(never)]
fn frame<const B: u32>(v: &mut [u32], w: &mut [u32], m: usize, root: u32) {
    let at = pins(m, root);
    for x in at {
        v[x] |= 4096 << B;
    }
    let v = &v[..1 << B];
    let mask = (1 << B) - 1;
    for (src, dst) in v[..m]
        .as_chunks::<8>()
        .0
        .iter()
        .zip(w.as_chunks_mut::<8>().0)
    {
        let ahead = src.map(|e| v[(e & mask) as usize]);
        *dst = std::array::from_fn(|i| {
            let x = src[i];
            let y = ahead[i];
            let take = (x.wrapping_sub(32 << B) < 95 << B) & (y < (128 << B));
            if take {
                ((x & !mask) << 7) | y
            } else {
                x
            }
        });
    }
    for i in (m & !7)..m {
        let x = v[i];
        w[i] = join::<B>(x, v[(x & mask) as usize]);
    }
    for x in at {
        w[x] &= !(4096 << B);
    }
}
