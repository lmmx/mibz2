// Only active interiors need a successor. A tail keeps its old successor,
// which fits in an ordinary slot and is never followed. A terminal on side
// zero keeps just its final successor; on side one its final coordinate.
type Top = [u32; 4];
const TAG: u32 = 0xfff0_0000;
const MASK: u32 = 0xffff;

fn form_pop(raw: &[u32], order: &[u32], n: u32, a: &mut [Top]) -> Option<(usize, usize, usize)> {
    let s = order.len();
    if a.len() > 0xfff0 {
        return None;
    }
    let (mut x, mut g) = (0usize, s);
    let (mut start, mut base, mut widest) = (0, 0, 0);
    a[0] = [0; 4];
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let t = Strip::unpack(sw);
        if start < t.from {
            let w = t.from - start;
            widest = widest.max(w);
            g += 1;
            a[g] = [x as u32, TAG + base, w, 0];
            a[x][0] |= (g as u32) << 16;
            x = g;
            base += w;
        }
        let z = i + 1;
        a[z] = [x as u32, 0, t.width, flat_atom(t.byte)];
        a[x][0] |= (z as u32) << 16;
        x = z;
        widest = widest.max(t.width);
        start = t.from + t.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        g += 1;
        a[g] = [x as u32, TAG + base, w, 0];
        a[x][0] |= (g as u32) << 16;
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
            a[p] = [TAG + p as u32 + 1, j as u32, w, 0];
            a[j][1] |= (p as u32) << 16;
            j = p;
        }
        a[k + 1][1] = j as u32;
        a[j][1] |= (id + 1) << 16;
        j = k + 1;
        start = to + (sw[2] >> 8);
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        p += 1;
        a[p] = [TAG, j as u32, w, 0];
        a[j][1] |= (p as u32) << 16;
        j = p;
    }
    if widest > CERTIFIED_WIDTH {
        return None;
    }
    a[p][0] = TAG;
    Some((x, j, g + (p - 2 * s - 1)))
}

#[inline(always)]
fn splice<const SIDE: usize>(
    a: &mut [Top],
    at: usize,
    moved: usize,
    link: u32,
    prev: usize,
) -> usize {
    let next = (link >> 16) as usize;
    a[next][SIDE] = (a[next][SIDE] & !MASK) | moved as u32;
    a[at][SIDE] = (link & MASK) | (moved as u32) << 16;
    a[moved][SIDE] = (link & !MASK) | at as u32;
    if prev == at {
        moved
    } else {
        prev
    }
}
fn reduce_pop(
    a: &mut [Top],
    mut x: usize,
    mut y: usize,
    mut n: u32,
    tape: &mut FlatSlice<'_>,
    steps: &mut usize,
) -> Option<usize> {
    let mut taken = 0;
    while n != 0 && !tape.failed {
        let [xp, l, u, wx] = a[x];
        let [t, yp, v, wy] = a[y];
        let px = (xp & MASK) as usize;
        let py = (yp & MASK) as usize;
        let w = u.min(v);
        assert!(w > 0 && w <= n);
        n -= w;
        taken += 1;
        if x == y {
            x = px;
            y = py;
            continue;
        }
        let word = tape.put(wx, wy);
        if u > v {
            let rest = u - v;
            a[x][2] = rest;
            a[y][3] = word;
            if l >= TAG {
                a[y][1] = l + rest;
                y = py;
            } else {
                y = splice::<1>(a, x, y, l, py);
            }
        } else if u < v {
            a[x][3] = word;
            a[y][2] = v - u;
            if t >= TAG {
                a[x][0] = t;
                a[y][0] = TAG + x as u32;
                x = px;
            } else {
                x = splice::<0>(a, y, x, t, px);
            }
        } else {
            // Drop both tails, link the remaining upper y to lower x.
            if l < TAG {
                let p = (l & MASK) as usize;
                let r = (l >> 16) as usize;
                a[p][1] = (a[p][1] & MASK) | (y as u32) << 16;
                a[r][1] = (a[r][1] & !MASK) | y as u32;
            }
            a[y][1] = l;
            a[y][3] = word;
            y = if py == x { y } else { py };
            x = px;
        }
    }
    *steps = taken;
    if tape.failed {
        return None;
    }
    assert_eq!(y, 0);
    Some(x)
}
