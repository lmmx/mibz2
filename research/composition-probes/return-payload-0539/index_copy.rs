type Tape = [u8; FLAT_SPACE + 32];

#[inline(never)]
fn large(data: &mut Tape, stop: &mut usize, x: u32, y: u32) -> u32 {
    let mut t = FlatSlice {
        v: data,
        limit: FLAT_SPACE,
        stop: *stop,
        failed: false,
    };
    let z = t.put(x, y);
    *stop = t.stop;
    z
}
#[inline(always)]
fn join(data: &mut Tape, stop: &mut usize, x: u32, y: u32) -> u32 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }
    let (m, n) = ((x >> 19) as usize, (y >> 19) as usize);
    let at = *stop;
    let end = at + m + n;
    if m <= 32 && n <= 32 && end <= FLAT_SPACE {
        let p = (x & FLAT_MASK) as usize;
        let q = (y & FLAT_MASK) as usize;
        // q+n <= at, so an overlap with this first store affects
        // only bytes beyond y's payload. The second transfer writes
        // no part of x's output. The masks index the provisioned tape.
        data.copy_within(p..p + 32, at & (FLAT_SPACE - 1));
        data.copy_within(q..q + 32, (at + m) & (FLAT_SPACE - 1));
        *stop = end;
        return at as u32 | (((m + n) as u32) << 19);
    }
    large(data, stop, x, y)
}
