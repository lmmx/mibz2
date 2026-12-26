// P66. Artificial address ledger only. P39 fields, P60 events and grant.
// L/F mode selects the physical numbering. The queue stream is synthetic,
// checked against every real ordinal including the leading and tail seams.
fn replay(file: &Block, seq: &Schedule, mode: &str, align: [u32; 3], warm: bool) -> [usize; 8] {
    let [h, r, b] = align;
    let r = r + (1 << 22);
    let b = b + (2 << 22);
    let ns = file.l.len() as u32;
    let a = h + 20 * ns;
    let limit = a + 16 * (3 * ns + 3);
    let by_f = mode.starts_with('F');
    let what = &mode[1..];
    let gstep = if by_f { 12 } else { 8 };
    let gbase = limit - gstep * (ns + 1);
    let (stride, step) = match what {
        "replay" => (16, 0),
        "ordinal" => (16, 4),
        "pair" | "jump" => (8, 8),
        "direct" | "both" => (8, 12),
        _ => unreachable!(),
    };
    let first = b + 2048;
    let retained = first + 1024;
    let bound = retained + 1088;
    let amount = bound + 1024;
    let counter = amount + 1024;
    let join = counter + 2048;
    let qbase = h + stride * ns;
    assert!(qbase + step * ns <= a);
    let mut mem = Cache(Level::new(32), Level::new(256));
    if warm {
        mem.access(r, 12 * ns, 0);
        mem.0.misses = [0; 3];
        mem.1.misses = [0; 3];
    }
    let aname = |j: u32| {
        if by_f && j != 0 {
            file.l[j as usize - 1][3] + 1
        } else {
            j
        }
    };
    let bname = |k: u32| {
        if k > ns {
            0
        } else if by_f || k == 0 {
            k
        } else {
            file.f[k as usize - 1][1] + 1
        }
    };
    let mut starts = [0u32; 257];
    for row in &file.l {
        starts[(row[4] & 255) as usize + 1] += 1;
    }
    for j in 0..256 {
        starts[j + 1] += starts[j];
    }
    let mut count = starts;
    let mut previous = [u32::MAX; 256];
    let mut tail = [0; 256];
    let mut slot = vec![u32::MAX; ns as usize];
    let mut first_slot = vec![false; ns as usize];
    let mut jumps = vec![false; ns as usize + 1];
    mem.access(b, 2048, 0);
    if step > 0 {
        mem.access(amount, 3072, 0);
    }
    if !by_f {
        mem.access(join, 3072, 0);
    }
    mem.access(a, 16, 0);
    let mut past = 0;
    let mut fb = 0;
    let mut ng = 0;
    let mut prior = 0;
    for &[id, ord, rank, k, tag] in &file.l {
        let c = tag & 255;
        let j = c as usize;
        mem.access(r + 12 * ord, 12, 0);
        while fb < tag >> 8 {
            for base in [first, retained, b + 1024, bound] {
                mem.access(base + 4 * fb, 4, 0);
            }
            fb += 1;
        }
        mem.access(gbase + gstep * ng, gstep, 0);
        ng += u32::from(id > past + 1);
        past = id;
        let me = aname(ord + 1);
        mem.access(b + 1024 + 4 * c, 4, 0);
        if by_f {
            mem.access(a + 16 * prior, 4, 0);
            prior = me;
        } else {
            mem.access(join + 12 * c, 12, 0);
            if tail[j] > 0 {
                mem.access(a + 16 * tail[j] + 4, 4, 0);
            }
            tail[j] = me;
        }
        mem.access(a + 16 * me, 16, 0);
        if step > 0 {
            mem.access(amount + 4 * c, 4, 0);
            mem.access(counter + 8 * c, 8, 0);
            let p = count[j];
            assert!(p <= k && k < starts[j + 1]);
            mem.access(qbase + p * step, step, 0);
            if previous[j] != rank {
                slot[k as usize] = p;
                count[j] += 1;
            }
            previous[j] = rank;
            if stride == 16 {
                mem.access(b + 4 * c, 4, 0);
            }
        } else {
            mem.access(b + 4 * c, 4, 0);
        }
        mem.access(h + stride * k, stride, 0);
    }
    while fb < 256 {
        for base in [first, retained, b + 1024, bound] {
            mem.access(base + 4 * fb, 4, 0);
        }
        fb += 1;
    }
    if past < file.domain {
        mem.access(gbase + gstep * ng, gstep, 0);
        ng += 1;
    }
    assert_eq!(seq.ng, ng);
    // A single descending seam loop. For a first offer consult the preceding
    // endpoint via the already available starts; no access outside its byte.
    let mut scheduled = 0;
    for j in (0..256).rev() {
        let off = j as u32;
        mem.access(b + 1024 + 4 * off, 4, 0);
        let lo = starts[j];
        let hi = starts[j + 1];
        if lo == hi {
            continue;
        }
        if !by_f {
            mem.access(join + 12 * off, 12, 0);
            mem.access(a + 16 * bname(lo + 1) + 4, 4, 0);
            mem.access(a + 16 * bname(hi) + 4, 4, 0);
        }
        if step == 0 {
            continue;
        }
        mem.access(counter + 8 * off, 8, 0);
        mem.access(amount + 4 * off, 4, 0);
        mem.access(qbase + step * lo, step, 0);
        mem.access(h + stride * lo, stride, 0);
        if lo != 0 {
            mem.access(h + stride * (lo - 1), stride, 0);
        }
        let left = if lo > 0 {
            file.f[lo as usize - 1][2]
        } else {
            0
        };
        let discard = left == file.f[lo as usize][2];
        let start = lo + u32::from(discard);
        if discard {
            slot[lo as usize] = u32::MAX;
        }
        let end = count[j];
        scheduled += end - start;
        if what == "jump" {
            if end < hi {
                mem.access(qbase + step * end, step, 0);
                jumps[end as usize] = true;
            }
            if discard {
                jumps[lo as usize] = true;
            }
        }
        if start < end {
            first_slot[start as usize] = true;
            if what == "direct" {
                mem.access(qbase + step * (end - 1) + 8, 4, 0);
            }
        }
    }
    let mut next = 0;
    let mut emitted = 0;
    let mut installed = 0;
    let mut rank = 0;
    let (mut head_a, mut head_b, mut na, mut nb) = (0, 0, 0, 0);
    let mut last = ns;
    let mut k = 0;
    let mut ip = 0;
    let mut first_pos = bname(1);
    let mut last_pos = bname(ns);
    for &[op, id, q, p, z] in &seq.op {
        match op {
            0 => {
                assert_eq!(id, emitted);
                mem.access(gbase + gstep * id, gstep, 1);
                emitted += 1;
            }
            7 => assert_eq!(emitted, ng),
            1..=3 => {
                assert_eq!(id, last + 1);
                if emitted < ng {
                    assert!(a + 16 * (id + 1) <= gbase + gstep * emitted);
                }
                assert!(a + 16 * (id + 1) <= limit);
                last = id;
                mem.access(a + 16 * id, 16, 1);
                if op == 1 {
                    assert!(p <= ns && z <= ns);
                    mem.access(a + 16 * aname(p), 4, 1);
                    mem.access(a + 16 * aname(z), 4, 1);
                } else {
                    mem.access(a + 16 * na, 4, 1);
                    if na == 0 {
                        head_a = id;
                    }
                    na = id;
                }
                if op == 2 {
                    if k == 0 {
                        first_pos = id;
                    }
                    if k == ns {
                        last_pos = id;
                    }
                    let prev = bname(k);
                    let succ = bname(k + 1);
                    // Two scattered stores. In L names without an address
                    // ticket the predecessor is also read via its successor.
                    if !by_f && step != 12 && k < ns {
                        mem.access(h + stride * k, stride, 1);
                        mem.access(a + 16 * succ + 4, 4, 1);
                    }
                    mem.access(a + 16 * prev + 4, 4, 1);
                    mem.access(a + 16 * succ + 4, 4, 1);
                    ip += 1;
                } else {
                    mem.access(a + 16 * nb + 4, 4, 1);
                    if nb == 0 {
                        head_b = id;
                    }
                    nb = id;
                }
            }
            4 => {
                assert!(na == id && nb == id);
                mem.access(a + 16 * id + 8, 4, 1);
            }
            5 => {
                assert!(q == k && aname(id) == bname(k + 1));
                if step == 0 {
                    mem.access(h + stride * k, 16, 1);
                }
                k += 1;
            }
            6 => {
                assert_eq!(k, id);
                let now = file.f[k as usize][2];
                if step == 0 {
                    mem.access(h + stride * k, 8, 1);
                } else if now > rank {
                    let at = slot[k as usize];
                    assert!(at < ns && at >= next);
                    if what == "jump" {
                        if at > next {
                            assert!(jumps[next as usize]);
                            mem.access(qbase + step * next, step, 1);
                        }
                    } else if first_slot[at as usize] && what != "direct" {
                        let c = file.f[k as usize][4] & 255;
                        mem.access(counter + 8 * c, 8, 1);
                    }
                    mem.access(qbase + step * at, step, 1);
                    next = at + 1;
                    installed += 1;
                    if step == 4 {
                        mem.access(h + stride * k, 16, 1);
                        if k > 0 {
                            mem.access(h + stride * (k - 1), 16, 1);
                        }
                    }
                } else {
                    assert_eq!(slot[k as usize], u32::MAX);
                }
                rank = now;
            }
            _ => unreachable!(),
        }
    }
    if what == "jump" && next < ns {
        assert!(jumps[next as usize]);
        mem.access(qbase + step * next, step, 1);
    }
    assert_eq!(
        (k, emitted, installed, last),
        (ns, ng, scheduled, seq.slots)
    );
    for v in [
        0,
        head_a,
        head_b,
        na,
        nb,
        aname(1),
        aname(ns),
        first_pos,
        last_pos,
    ] {
        mem.access(a + 16 * v, 16, 1);
    }
    for c in 0..256 {
        mem.access(bound + 4 * c, 4, 2);
    }
    for &(lo, hi, c) in &file.ranges {
        mem.access(b + 4 * c, 4, 2);
        for j in lo.saturating_sub(1)..(hi + 1).min(ns) {
            if file.f[j as usize][4] & 255 == c {
                mem.access(h + stride * j, stride, 2);
                if stride == 8 {
                    mem.access(r + 12 * file.f[j as usize][1], 12, 2);
                }
            }
        }
    }
    let mut cost = [0; 6];
    cost[..3].copy_from_slice(&mem.0.misses);
    cost[3..].copy_from_slice(&mem.1.misses);
    [
        cost[0],
        cost[1],
        cost[2],
        cost[3],
        cost[4],
        cost[5],
        installed as usize,
        ip as usize,
    ]
}
