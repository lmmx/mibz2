// Research overlay inserted into out_scratch_flat.rs in a private build.
// All pointers are checked indices. N = [J, S | T<<16, width, word].
type GNode = [u32; 4];

#[inline(always)]
fn pair(a: &mut [GNode], g: usize, b: usize) {
    a[g][1] = (a[g][1] & 0xffff0000) | b as u32;
    a[b][1] = (a[b][1] & 65535) | ((g as u32) << 16);
}
fn hole_form(
    raw: &[u32],
    order: &[u32],
    n: u32,
    a: &mut [GNode],
    ids: &mut [u32],
) -> Option<(usize, usize, usize, usize)> {
    let mut t = 0usize;
    let mut y = 0usize;
    let mut widest = 0;
    let mut start = 0;
    // A in physical order, B's prefix of terminals in parallel.
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            let w = s.from - start;
            widest = widest.max(w);
            t += 1;
            a[t] = [(t - 1) as u32, 0, w, 0];
            pair(a, y + 1, t);
            y = t;
        }
        t += 1;
        a[t] = [(t - 1) as u32, 0, s.width, flat_atom(s.byte)];
        ids[i] = t as u32;
        widest = widest.max(s.width);
        start = s.from + s.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        t += 1;
        a[t] = [(t - 1) as u32, 0, w, 0];
        pair(a, y + 1, t);
        y = t;
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            let w = s.to - start;
            widest = widest.max(w);
            t += 1;
            // S at this address may be filled before the node is created.
            a[t][0] = (t - 1) as u32;
            a[t][2] = w;
            a[t][3] = 0;
            pair(a, y + 1, t);
            y = t;
        }
        let b = ids[i] as usize;
        pair(a, y + 1, b);
        y = b;
        start = s.to + s.width;
    }
    if start < n {
        let w = n - start;
        widest = widest.max(w);
        t += 1;
        a[t][0] = (t - 1) as u32;
        a[t][2] = w;
        a[t][3] = 0;
        pair(a, y + 1, t);
        y = t;
    }
    if widest > CERTIFIED_WIDTH {
        return None;
    }
    pair(a, y + 1, 0);
    let w = (a[x + 1][1] & 65535) as usize;
    if x < t {
        let first = (a[1][1] & 65535) as usize;
        let after = (a[t + 1][1] & 65535) as usize;
        a[x + 1][0] = 0;
        a[1][0] = t as u32;
        pair(a, x + 1, first);
        pair(a, 1, after);
    }
    let h = if y == x {
        0
    } else if y == t {
        1
    } else {
        y + 1
    };
    if h != 0 {
        pair(a, h, w)
    }
    Some((x, y, h, t))
}

#[inline(never)]
fn hole_reduce(
    a: &mut [GNode],
    mut x: usize,
    mut y: usize,
    mut h: usize,
    mut left: u32,
    tape: &mut FlatSlice,
    steps: &mut usize,
) -> Option<(usize, usize, usize)> {
    let mut taken = 0;
    while left != 0 {
        let wx = a[x][2];
        let wy = a[y][2];
        let z = wx.min(wy);
        assert!(z > 0 && z <= left);
        left -= z;
        taken += 1;
        let v = (a[y][1] >> 16) as usize;
        let c = if wx < wy { x } else { y };
        a[h][0] = c as u32;
        if x != y {
            let w = tape.put(a[x][3], a[y][3]);
            if tape.failed {
                return None;
            }
            a[c][3] = w;
        }
        if wx < wy {
            a[y][2] = wy - wx;
            h = x;
            x = a[x][0] as usize;
        } else if wy < wx {
            a[x][2] = wx - wy;
            h = v;
            y = a[v][0] as usize;
        } else {
            let p = a[x][0] as usize;
            let q = a[v][0] as usize;
            let u = (a[x][1] & 65535) as usize;
            pair(a, v, u);
            if x != y {
                let b = (a[x][1] >> 16) as usize;
                pair(a, b, y);
            }
            h = if x == v { 0 } else { v };
            x = p;
            y = q;
        }
    }
    *steps = taken;
    Some((x, y, h))
}

// Follow B once in reverse. Every gap visited also gives an A successor,
// even at the exceptional junction. Do not overwrite any still-live J.
fn hole_release(a: &mut [GNode], x: usize, mut y: usize, h: usize, mut sum: u32) -> usize {
    let mut next = h;
    while y != 0 {
        let g = (a[y][1] >> 16) as usize;
        let w = a[y][2];
        assert!(w > 0 && w <= sum);
        sum -= w;
        a[y][1] = sum;
        a[y][0] |= (next as u32) << 16;
        if g == h {
            y = x;
            next = 0;
        } else {
            y = (a[g][0] & 65535) as usize;
            next = g;
        }
    }
    assert_eq!(sum, 0);
    next
}
