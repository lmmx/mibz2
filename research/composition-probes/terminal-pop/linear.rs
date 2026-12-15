// Even slots 2i+2 hold strips. Odd slots before them hold source gaps
// when present. With this numbering, both neighbouring top addresses
// and each strip's identity in image order are available without loads
// through a provisional list.
fn form_pop(raw: &[u32], order: &[u32], n: u32, a: &mut [Top]) -> Option<(usize, usize, usize)> {
    let s = order.len();
    if a.len() > 0xfff0 {
        return None;
    }
    let mut x = 0;
    let mut nodes = s;
    let (mut start, mut base, mut widest) = (0, 0, 0);
    let mut chunks = raw.chunks_exact(3).peekable();
    let mut z = 0usize;
    while let Some(sw) = chunks.next() {
        z += 2;
        let t = Strip::unpack(sw);
        if start < t.from {
            let w = t.from - start;
            widest = widest.max(w);
            nodes += 1;
            a[z - 1] = [x as u32 | (z as u32) << 16, TAG + base, w, 0];
            x = z - 1;
            base += w;
        }
        start = t.from + t.width;
        let next = z + 1 + usize::from(chunks.peek().is_some_and(|sw| sw[0] == start));
        a[z] = [
            x as u32 | (next as u32) << 16,
            0,
            t.width,
            flat_atom(t.byte),
        ];
        x = z;
        widest = widest.max(t.width);
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        nodes += 1;
        a[z + 1] = [x as u32, TAG + base, w, 0];
        x = z + 1;
    }
    let (mut j, mut p) = (0usize, 2 * s + 1);
    let mut prev = 0u32;
    start = 0;
    for &id in order {
        let k = id as usize;
        let sw = &raw[3 * k..3 * k + 3];
        let to = sw[1];
        let slot = 2 * k + 2;
        if start < to {
            let w = to - start;
            widest = widest.max(w);
            p += 1;
            a[p] = [TAG + p as u32 + 1, j as u32 | (slot as u32) << 16, w, 0];
            a[j][1] = prev | (p as u32) << 16;
            prev = p as u32;
        } else {
            a[j][1] = prev | (slot as u32) << 16;
            prev = j as u32;
        }
        j = slot;
        start = to + (sw[2] >> 8);
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        p += 1;
        a[p] = [TAG, j as u32, w, 0];
        a[j][1] = prev | (p as u32) << 16;
        j = p;
    } else {
        a[j][1] = prev;
    }
    if widest > CERTIFIED_WIDTH {
        return None;
    }
    a[p][0] = TAG;
    Some((x, j, nodes + (p - 2 * s - 1)))
}
