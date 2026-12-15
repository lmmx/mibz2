// Physical top slots: predecessor, lower locator, width, FlatSlice handle.
// Every lower locator is either a live slot or TAG + final left coordinate.
// Each live lower slot is (top slot id << 16 | lower predecessor).
type Top = [u32; 4];
const TAG: u32 = 65536;

fn form_pop(
    raw: &[u32],
    order: &[u32],
    n: u32,
    a: &mut [Top],
    b: &mut [u32],
    ids: &mut [u32],
) -> Option<(usize, usize, usize)> {
    let s = order.len();
    let mut x = s + 1;
    let (mut start, mut base, mut widest) = (0, 0, 0);
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let t = Strip::unpack(sw);
        if start < t.from {
            let w = t.from - start;
            widest = widest.max(w);
            x += 1;
            a[x] = [x as u32 - 1, TAG + base, w, 0];
            base += w;
        }
        x += 1;
        a[x] = [x as u32 - 1, 0, t.width, flat_atom(t.byte)];
        ids[i] = x as u32;
        widest = widest.max(t.width);
        start = t.from + t.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        x += 1;
        a[x] = [x as u32 - 1, TAG + base, w, 0];
    }
    let (mut j, mut p) = (0usize, 0usize);
    start = 0;
    for &id in order {
        let k = id as usize;
        let t = Strip::unpack(&raw[3 * k..3 * k + 3]);
        if start < t.to {
            let w = t.to - start;
            widest = widest.max(w);
            p += 1;
            j += 1;
            a[p] = [p as u32 - 1, j as u32, w, 0];
            b[j] = (p as u32) << 16 | (j as u32 - 1);
        }
        j += 1;
        let y = ids[k];
        a[y as usize][1] = j as u32;
        b[j] = y << 16 | (j as u32 - 1);
        start = t.to + t.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        p += 1;
        j += 1;
        a[p] = [p as u32 - 1, j as u32, w, 0];
        b[j] = (p as u32) << 16 | (j as u32 - 1);
    }
    if widest > CERTIFIED_WIDTH {
        return None;
    }
    // Terminal top slots form an ordered prefix below the source order.
    a[s + 2][0] = p as u32;
    Some((x, j, x - s - 1 + p))
}

fn reduce_pop(
    a: &mut [Top],
    b: &mut [u32],
    mut x: usize,
    mut j: usize,
    mut n: u32,
    tape: &mut FlatSlice<'_>,
    steps: &mut usize,
) -> Option<usize> {
    let mut taken = 0;
    while n != 0 && !tape.failed {
        let q = b[j];
        let y = (q >> 16) as usize;
        let [px, l, u, wx] = a[x];
        let [py, _, v, wy] = a[y];
        let w = u.min(v);
        assert!(w > 0 && w <= n);
        n -= w;
        taken += 1;
        if u > v {
            let word = tape.put(wx, wy);
            let rest = u - v;
            // The lower tail becomes free. Insert it as the residual
            // immediately before the lower image of the upper tail.
            a[x][2] = rest;
            a[y][3] = word;
            if l >= TAG {
                a[y][1] = l + rest;
            } else {
                let k = l as usize;
                b[j] = (x as u32) << 16 | (b[k] & 65535);
                b[k] = (y as u32) << 16 | j as u32;
                a[x][1] = j as u32;
                a[y][1] = l;
            }
            j = (q & 65535) as usize;
        } else {
            if x != y {
                let word = tape.put(wx, wy);
                // Keep Y's upper slot as the right fragment. If a
                // residual exists, insert the popped X immediately
                // below it and repoint the still-live lower tail.
                if u < v {
                    a[x] = [py, j as u32, v - u, wy];
                    b[j] = (x as u32) << 16 | (q & 65535);
                    a[y] = [x as u32, l, u, word];
                } else {
                    a[y][1] = l;
                    a[y][3] = word;
                    j = (q & 65535) as usize;
                }
                if l < TAG {
                    let k = l as usize;
                    b[k] = (y as u32) << 16 | (b[k] & 65535);
                }
            } else {
                j = (q & 65535) as usize;
            }
            x = px as usize;
        }
    }
    *steps = taken;
    if tape.failed {
        return None;
    }
    assert_eq!(j, 0);
    Some(x)
}

// Recover forward order for the stock sealer. All lower coordinates are final.
fn release_pop(a: &mut [Top], mut x: usize) -> u32 {
    let mut next = 0u32;
    while x != 0 {
        let p = a[x][0];
        assert!(a[x][1] >= TAG);
        a[x][1] -= TAG;
        a[x][0] = next << 16;
        next = x as u32;
        x = p as usize;
    }
    next
}
