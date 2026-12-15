const DIRECT: bool = !cfg!(any(form = "a", form = "floor"));
const Q: usize = if cfg!(form = "wide") { 128 } else { 32 };
const S: usize = 512;
const L: usize = if cfg!(form = "reg") {
    12
} else if cfg!(form = "many") {
    56
} else {
    32
};
const CENSUS: bool = cfg!(form = "trace");
#[inline(always)]
fn issue<const FULL: bool>(t: &[u32], rows: &mut [u32; L], tile: &mut [[u8; Q]; L], active: usize) {
    let end = if FULL { L } else { active };
    for j in 0..Q {
        for i in 0..end {
            let q = rows[i];
            let row = if DIRECT { q } else { q >> 8 };
            // SAFETY: entries are original LF links inside t, or artificial
            // links to the extra initialized rows, also in t.
            let next = unsafe { *t.get_unchecked(row as usize) };
            tile[i][j] = if DIRECT { next } else { q } as u8;
            if !cfg!(form = "c") {
                prefetch::<PF_L1>(t.as_ptr(), next >> 8);
            }
            rows[i] = if DIRECT { next >> 8 } else { next };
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
    let mut rows = [0u32; L];
    let mut tile = [[0u8; Q]; L];
    if cfg!(form = "floor") {
        for i in 0..L {
            rows[i] = tt.0[i * n / L];
        }
        for _ in 0..n / (Q * L) {
            issue::<true>(&tt.0, &mut rows, &mut tile, L);
            std::hint::black_box(&tile);
        }
        std::hint::black_box(rows);
        return;
    }
    let tick = || if CENSUS { crate::ns_cpu() } else { 0 };
    let start = tick();
    let t = &mut tt.0;
    t.reserve_exact(S * Q);
    t.extend((0..S * Q).map(|i| ((n + (i + 1) % (S * Q)) as u32) << 8));
    let anchor = |i: usize| (p as usize + i * n / S) % n;
    s.bufs.resize_with(S.max(s.bufs.len()), Vec::new);
    s.next.resize(S, 0);
    s.n = n;
    s.first = 0;
    let mut saved = [0u32; S];
    for i in 0..S {
        saved[i] = std::mem::replace(&mut t[anchor(i)], ((n + i * Q) as u32) << 8);
        s.bufs[i].clear();
        s.bufs[i].reserve(2 * n / S + 64);
    }
    let prepare = |i: usize, s: &mut SegScratch| {
        if DIRECT {
            s.bufs[i].push(saved[i] as u8);
            saved[i] >> 8
        } else {
            saved[i]
        }
    };
    for i in 0..L {
        rows[i] = prepare(i, s);
    }
    let mut ids: [usize; L] = std::array::from_fn(|i| i);
    let mut queued = L;
    let mut active = L;
    let prep = tick();
    let mut issued = 0;
    let mut small = 0;
    let mut full = 0;
    let mut smallsteps = 0;
    let mut sizes = [0; 4];
    while active > 0 {
        let entry = tick();
        if active == L {
            issue::<true>(t, &mut rows, &mut tile, L);
        } else {
            issue::<false>(t, &mut rows, &mut tile, active);
        }
        if CENSUS {
            issued += active * Q;
            if active < L {
                small += tick() - entry;
                smallsteps += active * Q;
                sizes[active.min(31) / 8] += active * Q;
            } else {
                full += tick() - entry;
            }
        }
        let mut i = 0;
        while i < active {
            let r = if DIRECT { rows[i] } else { rows[i] >> 8 } as usize;
            let id = ids[i];
            if r < n {
                s.bufs[id].extend_from_slice(&tile[i]);
            } else {
                let delta = r - n;
                s.bufs[id].extend_from_slice(&tile[i][..Q - usize::from(DIRECT) - delta % Q]);
                s.next[id] = delta / Q;
                if queued < S {
                    rows[i] = prepare(queued, s);
                    ids[i] = queued;
                    queued += 1;
                } else {
                    active -= 1;
                    ids[i] = ids[active];
                    rows[i] = rows[active];
                    tile[i] = tile[active];
                    continue;
                }
            }
            i += 1;
        }
    }
    for i in 0..S {
        t[anchor(i)] = saved[i];
    }
    t.truncate(n);
    let end = tick();
    s.assemble_reversed_with(out, k);
    if CENSUS {
        eprintln!(
            "phase {} {} {} {} {} {} {} {} {:?} {}",
            issued,
            smallsteps,
            prep - start,
            full,
            small,
            end - prep - full - small,
            tick() - end,
            n,
            sizes,
            s.bufs.iter().map(Vec::len).max().unwrap()
        );
    }
}
