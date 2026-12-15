// The filled batches belong to the segments themselves. No chunk transfer
// while full. A segment records a strided slice, a separate suffix if
// still live after the first unfilled batch, and its successor.
const S: usize = 512;
const L: usize = 32;
const Q: usize = if cfg!(form = "r64") { 64 } else { 32 };
const REVERSE: bool = !cfg!(any(form = "r", form = "r64"));
const BANK: bool = cfg!(any(
    form = "bank",
    form = "load",
    form = "burst",
    form = "rotate"
));
const BATCH: bool = cfg!(any(form = "load", form = "burst", form = "rotate"));
const STRIDE: usize = L * Q;

#[inline(always)]
fn step<const FULL: bool>(t: &[u32], rows: &mut [u32; L], dst: &mut [u8], active: usize) {
    let end = if FULL { L } else { active };
    assert!(dst.len() >= STRIDE && end <= L);
    for j in 0..Q {
        let col = if FULL && REVERSE { Q - j - 1 } else { j };
        if FULL && BANK {
            macro_rules! store {
                ($i:expr,$e:expr) => {{
                    let e = $e;
                    // SAFETY: each unrolled lane belongs to 0..L, col to 0..Q.
                    unsafe {
                        *dst.get_unchecked_mut($i * Q + col) = e as u8;
                    }
                    rows[$i] = e >> 8;
                    prefetch::<PF_L1>(t.as_ptr(), e >> 8);
                }};
            }
            macro_rules! read {
                ($i:expr) => {{
                    // SAFETY: entry links fit inside t by the table invariant.
                    unsafe { *t.get_unchecked(rows[$i] as usize) }
                }};
            }
            macro_rules! bank {
                ($base:expr) => {{
                    let a = $base;
                    if BATCH {
                        let w = [
                            read!(a),
                            read!(a + 1),
                            read!(a + 2),
                            read!(a + 3),
                            read!(a + 4),
                            read!(a + 5),
                            read!(a + 6),
                            read!(a + 7),
                        ];
                        store!(a, w[0]);
                        store!(a + 1, w[1]);
                        store!(a + 2, w[2]);
                        store!(a + 3, w[3]);
                        store!(a + 4, w[4]);
                        store!(a + 5, w[5]);
                        store!(a + 6, w[6]);
                        store!(a + 7, w[7]);
                    } else {
                        store!(a, read!(a));
                        store!(a + 1, read!(a + 1));
                        store!(a + 2, read!(a + 2));
                        store!(a + 3, read!(a + 3));
                        store!(a + 4, read!(a + 4));
                        store!(a + 5, read!(a + 5));
                        store!(a + 6, read!(a + 6));
                        store!(a + 7, read!(a + 7));
                    }
                }};
            }
            const { assert!(L == 32) };
            if cfg!(form = "burst") {
                for b in 0..4 {
                    bank!(b * 8);
                }
            } else {
                bank!(0);
                bank!(8);
                bank!(16);
                bank!(24);
            }
            continue;
        }
        for i in 0..end {
            // SAFETY: every link is below t.len(). Initial rows use saved links,
            // and only links read from this same extended t replace them here.
            let e = unsafe { *t.get_unchecked(rows[i] as usize) };
            rows[i] = e >> 8;
            prefetch::<PF_L1>(t.as_ptr(), e >> 8);
            // SAFETY: i < L, j < Q, dst has at least STRIDE bytes.
            unsafe {
                *dst.get_unchecked_mut(i * Q + col) = e as u8;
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
    k: crate::Kernels,
) {
    let n = tt.len();
    if n < MIN_SEGMENTED || n > 1 << 23 {
        return walk_back(tt, p, out);
    }
    assert!((p as usize) < n);
    let t = &mut tt.0;
    t.reserve_exact(S * Q);
    t.extend((0..S * Q).map(|i| ((n + (i + 1) % (S * Q)) as u32) << 8));
    let anchor = |i: usize| (p as usize + i * n / S) % n;
    s.bufs.resize_with((L + 1).max(s.bufs.len()), Vec::new);
    let (ribbon, tail) = s.bufs.split_first_mut().unwrap();
    if ribbon.len() < n + S * Q {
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
    out.clear();
    out.reserve(n);
    let dst = &mut out.spare_capacity_mut()[..n];
    let mut at = n;
    let mut id = 0;
    loop {
        at -= 1;
        dst[at].write(saved[id] as u8);
        let mut at_chunk = begin[id] as usize;
        let mut left = len[id] as usize;
        if REVERSE {
            while left >= Q {
                at -= Q;
                assert!(at_chunk + Q <= ribbon.len());
                // SAFETY: source and destination slices are valid, nonoverlapping.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        ribbon.as_ptr().add(at_chunk),
                        dst[at..at + Q].as_mut_ptr().cast::<u8>(),
                        Q,
                    );
                }
                left -= Q;
                at_chunk += STRIDE;
            }
            if left > 0 {
                at -= left;
                let src = &ribbon[at_chunk + Q - left..at_chunk + Q];
                // SAFETY: checked disjoint slices, same length.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        src.as_ptr(),
                        dst[at..at + left].as_mut_ptr().cast::<u8>(),
                        left,
                    );
                }
            }
        } else {
            while left > 0 {
                let take = left.min(Q);
                at -= take;
                let d = dst[at..at + take].as_mut_ptr().cast::<u8>();
                let src = ribbon[at_chunk..at_chunk + take].as_ptr();
                // SAFETY: checked source and destination slices are disjoint.
                unsafe {
                    reverse_copy_scalar(src, d, take);
                }
                at_chunk += STRIDE;
                left -= take;
            }
        }
        if suffix[id] != 0 {
            let bytes = &tail[suffix[id] as usize - 1];
            at -= bytes.len();
            let d = dst[at..at + bytes.len()].as_mut_ptr().cast::<u8>();
            // SAFETY: checked slices are disjoint, k.avx2 requires detection.
            if k.avx2 && bytes.len() >= 32 {
                unsafe {
                    reverse_copy_avx2(bytes.as_ptr(), d, bytes.len());
                }
            } else {
                unsafe {
                    reverse_copy_scalar(bytes.as_ptr(), d, bytes.len());
                }
            }
        }
        id = s.next[id];
        if id == 0 {
            break;
        }
    }
    assert!(at < n);
    repeat_cycle(dst, n - at);
    // SAFETY: segments have written all of dst[at..], repeat_cycle fills its prefix.
    unsafe {
        out.set_len(n);
    }
}
