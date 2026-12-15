// Each original strip starts as slot i+1 in BOTH orders. The two kinds
// of gaps fill disjoint ranges after those slots. There is no id stream
// and no scatter into the opposite order while constructing either one.
fn form_pop(
    raw: &[u32],
    order: &[u32],
    n: u32,
    a: &mut [Top],
    b: &mut [u32],
    _ids: &mut [u32],
) -> Option<(usize, usize, usize)> {
    let s = order.len();
    let mut x = 0;
    let mut g = s;
    let (mut start, mut base, mut widest) = (0, 0, 0);
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let t = Strip::unpack(sw);
        if start < t.from {
            let w = t.from - start;
            widest = widest.max(w);
            g += 1;
            a[g] = [x as u32, TAG + base, w, 0];
            x = g;
            base += w;
        }
        let z = i + 1;
        a[z] = [x as u32, z as u32, t.width, flat_atom(t.byte)];
        x = z;
        widest = widest.max(t.width);
        start = t.from + t.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        g += 1;
        a[g] = [x as u32, TAG + base, w, 0];
        x = g;
    }
    let (mut j, mut p) = (0usize, 2 * s + 1);
    start = 0;
    for &id in order {
        let k = id as usize;
        let sw = &raw[3 * k..3 * k + 3];
        let to = sw[1];
        if start < to {
            let w = to - start;
            widest = widest.max(w);
            p += 1;
            a[p] = [TAG + p as u32 + 1, p as u32, w, 0];
            b[p] = (p as u32) << 16 | j as u32;
            j = p;
        }
        b[k + 1] = (id + 1) << 16 | j as u32;
        j = k + 1;
        start = to + (sw[2] >> 8);
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        p += 1;
        a[p] = [TAG, p as u32, w, 0];
        b[p] = (p as u32) << 16 | j as u32;
        j = p;
    }
    if widest > CERTIFIED_WIDTH {
        return None;
    }
    a[p][0] = TAG;
    Some((x, j, g + (p - 2 * s - 1)))
}
