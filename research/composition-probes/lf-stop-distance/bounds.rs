// The filled batches belong to the segments themselves. No chunk transfer
// while full. A segment records a strided slice, a separate suffix if
// still live after the first unfilled batch, and its successor.
const S: usize = 512;
const L: usize = 32;
const Q: usize = 32;
const MASK: bool = cfg!(form = "mask");
const CHECKED: bool = !cfg!(form = "proof");
const CAP: usize = 1 << 20;
const STRIDE: usize = L * Q;

#[inline(always)]
fn step<const FULL: bool>(t: &[u32], rows: &mut [u32; L], dst: &mut [u8], active: usize) {
    assert!(dst.len() >= STRIDE && active <= L);
    let read = |row: u32| {
        if MASK {
            t[..CAP][(row as usize) & (CAP - 1)]
        } else if CHECKED {
            t[row as usize]
        } else {
            // SAFETY: all initial rows are original links and every
            // subsequent link comes from the in-range extended table.
            unsafe { *t.get_unchecked(row as usize) }
        }
    };
    for j in 0..Q {
        if FULL {
            macro_rules! store {
                ($i:expr,$e:expr) => {{
                    let e = $e;
                    dst[$i * Q + Q - 1 - j] = e as u8;
                    rows[$i] = e >> 8;
                    prefetch::<PF_L1>(t.as_ptr(), e >> 8);
                }};
            }
            macro_rules! bank {
                ($base:expr) => {{
                    let a = $base;
                    let w = [
                        read(rows[a]),
                        read(rows[a + 1]),
                        read(rows[a + 2]),
                        read(rows[a + 3]),
                        read(rows[a + 4]),
                        read(rows[a + 5]),
                        read(rows[a + 6]),
                        read(rows[a + 7]),
                    ];
                    store!(a, w[0]);
                    store!(a + 1, w[1]);
                    store!(a + 2, w[2]);
                    store!(a + 3, w[3]);
                    store!(a + 4, w[4]);
                    store!(a + 5, w[5]);
                    store!(a + 6, w[6]);
                    store!(a + 7, w[7]);
                }};
            }
            const { assert!(L == 32) };
            bank!(0);
            bank!(8);
            bank!(16);
            bank!(24);
        } else {
            for i in 0..active {
                let e = read(rows[i]);
                rows[i] = e >> 8;
                prefetch::<PF_L1>(t.as_ptr(), e >> 8);
                dst[i * Q + j] = e as u8;
            }
        }
    }
}
#[inline(never)]
pub(crate) fn ramp_walk(
    tt: &mut TVector,
    p: u32,
    out: &mut Vec<u8>,
    s: &mut SegScratch,
    _k: crate::Kernels,
) {
    let n = tt.len();
    if !(MIN_SEGMENTED..=900000).contains(&n) {
        return walk_back(tt, p, out);
    }
    assert!((p as usize) < n);
    let t = &mut tt.0;
    let extra = if MASK { CAP - n } else { S * Q };
    if t.try_reserve_exact(extra).is_err() {
        return walk_back(tt, p, out);
    }
    t.extend((0..S * Q).map(|i| ((n + (i + 1) % (S * Q)) as u32) << 8));
    if MASK {
        t.resize(CAP, 0);
    }
    let anchor = |i: usize| (p as usize + i * n / S) % n;
    s.bufs.resize_with((L + 1).max(s.bufs.len()), Vec::new);
    let (ribbon, tail) = s.bufs.split_first_mut().unwrap();
    if ribbon.len() < n + S * Q {
        ribbon.reserve_exact(n + S * Q - ribbon.len());
        ribbon.resize(n + S * Q, 0);
    }
    for b in &mut tail[..L] {
        b.clear();
    }
    s.next.resize(S, 0);
    let mut saved = [0u32; S];
    let mut begin = [0u32; S];
    let mut len = [0u32; S];
    let mut suffix = [0u8; S];
    for i in 0..S {
        saved[i] = std::mem::replace(&mut t[anchor(i)], ((n + i * Q) as u32) << 8);
    }
    let mut rows: [u32; L] = std::array::from_fn(|i| saved[i] >> 8);
    let mut ids: [usize; L] = std::array::from_fn(|i| {
        begin[i] = (i * Q) as u32;
        i
    });
    let mut queued = L;
    let mut pos = 0;
    loop {
        step::<true>(t, &mut rows, &mut ribbon[pos..pos + STRIDE], L);
        pos += STRIDE;
        if rows.iter().copied().max().unwrap() < n as u32 {
            continue;
        }
        let mut drain = false;
        for i in 0..L {
            let r = rows[i] as usize;
            if r >= n {
                let id = ids[i];
                let delta = r - n;
                s.next[id] = delta / Q;
                let count = (pos + i * Q - begin[id] as usize) / STRIDE;
                len[id] = (count * Q - 1 - delta % Q) as u32;
                if queued < S {
                    begin[queued] = (pos + i * Q) as u32;
                    rows[i] = saved[queued] >> 8;
                    ids[i] = queued;
                    queued += 1;
                } else {
                    ids[i] = S;
                    drain = true;
                }
            }
        }
        if drain {
            break;
        }
    }
    let mut active = 0;
    for i in 0..L {
        let id = ids[i];
        if id != S {
            len[id] = (((pos + i * Q - begin[id] as usize) / STRIDE) * Q) as u32;
            suffix[id] = (active + 1) as u8;
            rows[active] = rows[i];
            ids[active] = id;
            active += 1;
        }
    }
    let mut tile = [0u8; STRIDE];
    while active > 0 {
        step::<false>(t, &mut rows, &mut tile, active);
        for i in (0..active).rev() {
            let id = ids[i];
            let r = rows[i] as usize;
            let b = &mut tail[suffix[id] as usize - 1];
            if r < n {
                b.extend_from_slice(&tile[i * Q..(i + 1) * Q]);
            } else {
                let delta = r - n;
                b.extend_from_slice(&tile[i * Q..(i + 1) * Q - 1 - delta % Q]);
                s.next[id] = delta / Q;
                active -= 1;
                rows[i] = rows[active];
                ids[i] = ids[active];
            }
        }
    }
    for i in 0..S {
        t[anchor(i)] = saved[i];
    }
    t.truncate(n);
    out.resize(n, 0);
    let mut at = n;
    let mut id = 0;
    loop {
        at -= 1;
        out[at] = saved[id] as u8;
        let mut offset = begin[id] as usize;
        let mut left = len[id] as usize;
        while left >= Q {
            at -= Q;
            out[at..at + Q].copy_from_slice(&ribbon[offset..offset + Q]);
            offset += STRIDE;
            left -= Q;
        }
        if left > 0 {
            at -= left;
            out[at..at + left].copy_from_slice(&ribbon[offset + Q - left..offset + Q]);
        }
        if suffix[id] != 0 {
            let b = &mut tail[suffix[id] as usize - 1];
            at -= b.len();
            b.reverse();
            out[at..at + b.len()].copy_from_slice(b);
        }
        id = s.next[id];
        if id == 0 {
            break;
        }
    }
    repeat_cycle(out, n - at);
}
