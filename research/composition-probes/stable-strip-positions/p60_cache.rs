// P60. Address model only. Appended after the P55 definition of trial.
// Every position in each stream is checked against the installed S ids.
// The cache records reads/writes, not predictions of issue or latency.
fn eager(file: &Block, seq: &Schedule, mode: &str, align: [u32; 3], warm: bool) -> [usize; 6] {
    let [h, r, b] = align;
    let r = r + (1 << 22);
    let b = b + (2 << 22);
    let ns = file.l.len() as u32;
    let a = h + 20 * ns;
    let top = a + 16 * (3 * ns + 3);
    let mask = match mode {
        "mask16" => 16,
        "mask32" => 32,
        "mask64" => 64,
        _ => 0,
    };
    let late = matches!(mode, "late" | "late_top");
    let step = match mode {
        "eager3" | "commit3" => 12,
        "eager2" | "commit2" => 8,
        "ord16" => 2,
        "ordinal" | "pwidth" | "pwidth_top" => 4,
        "raw" | "late" | "late_top" => 0,
        _ => {
            assert_ne!(mask, 0);
            0
        }
    };
    let tail = step > 4 || mode == "pwidth_top";
    let bits_size = if mask != 0 {
        ns.div_ceil(mask) * (mask / 8)
    } else {
        0
    };
    let guide = if tail {
        top - step * (ns + 1)
    } else {
        h + 16 * ns
    };
    if tail {
        assert!(guide >= a + 16 * (ns + 1));
    } else {
        assert!(guide + bits_size + ns * step <= a);
    }
    let mut mem = Cache(Level::new(32), Level::new(256));
    if warm {
        mem.access(r, 12 * ns, 0);
        mem.0.misses = [0; 3];
        mem.1.misses = [0; 3];
    }
    let cursor = b + 1024;
    let first = cursor + 1024;
    let retained = first + 1024;
    let bounds = retained + 1088;
    mem.access(b, 2048, 0);
    mem.access(a, 16, 0);
    let mut fb = 0;
    let mut old = 0;
    let mut count = 0;
    let mut committed = Vec::new();
    for &[id, ord, _, k, tag] in &file.l {
        let c = tag & 255;
        mem.access(r + 12 * ord, 12, 0);
        while fb < tag >> 8 {
            mem.access(first + 4 * fb, 4, 0);
            mem.access(retained + 4 * fb, 4, 0);
            mem.access(cursor + 4 * fb, 4, 0);
            mem.access(bounds + 4 * fb, 4, 0);
            fb += 1;
        }
        let live = old + 1 < id;
        if step > 0 && (live || !mode.starts_with("eager")) {
            assert!(count <= ord && ord < ns);
            mem.access(guide + step * count, step, 0);
        }
        if mask > 0 && ((ord + 1) % mask == 0 || ord + 1 == ns) {
            mem.access(guide + ord / mask * (mask / 8), mask / 8, 0);
        }
        if live {
            committed.push(ord);
            count += 1;
        }
        old = id;
        if mode == "late_top" {
            mem.access(a + 16 * (ord + 1) + 8, 8, 0);
        } else if !late {
            mem.access(a + 16 * (ord + 1), 16, 0);
        }
        mem.access(cursor + 4 * c, 4, 0);
        mem.access(b + 4 * c, 4, 0);
        mem.access(h + 16 * k, 16, 0);
    }
    while fb < 256 {
        mem.access(first + 4 * fb, 4, 0);
        mem.access(retained + 4 * fb, 4, 0);
        mem.access(cursor + 4 * fb, 4, 0);
        mem.access(bounds + 4 * fb, 4, 0);
        fb += 1;
    }
    if old < file.domain {
        if step > 4 {
            mem.access(guide + step * count, step, 0);
        }
        committed.push(ns);
        count += 1;
    }
    assert_eq!(count, seq.ng);
    let (mut neg_a, mut neg_b, mut pos_b) = (0, 0, 0);
    let (mut head_a, mut head_b, mut fhead) = (0, 0, 0);
    let mut pos_a = 0;
    let (mut raw_read, mut issued, mut units) = (0, 0, 0);
    let mut last = ns;
    let mut consumed = 0;
    for &[op, id, q, p, z] in &seq.op {
        match op {
            0 | 7 => {
                let end = op == 7;
                if !end {
                    assert_eq!(id, consumed);
                    assert_eq!(q, committed[id as usize]);
                    consumed += 1;
                    if step > 4 || (step != 0 && q < ns) {
                        mem.access(guide + step * id, step, 1);
                    }
                } else {
                    assert_eq!((q, consumed), (ns, count));
                }
                if mask != 0 {
                    let limit = if q == ns {
                        ns.div_ceil(mask)
                    } else {
                        1 + q / mask
                    };
                    while units < limit {
                        mem.access(guide + units * (mask / 8), mask / 8, 1);
                        units += 1;
                    }
                }
                if step == 0 && mask == 0 {
                    // Read one strip ahead. Emit an S only when its
                    // preceding G has been consumed, even on the tail.
                    while issued < q {
                        if raw_read == issued {
                            mem.access(r + 12 * raw_read, 12, 1);
                            raw_read += 1;
                        }
                        issued += 1;
                        if late {
                            mem.access(a + 16 * pos_a, 4, 1);
                            if mode == "late" {
                                mem.access(a + 16 * issued + 8, 8, 1);
                            }
                            pos_a = issued;
                        }
                    }
                    if q < ns && raw_read == q {
                        mem.access(r + 12 * q, 12, 1);
                        raw_read += 1;
                    }
                } else if !end && step <= 4 && q < ns {
                    if q > 0 && !mode.starts_with("pwidth") {
                        mem.access(r + 12 * (q - 1), 12, 1);
                    }
                    mem.access(r + 12 * q, 4, 1);
                }
            }
            1..=3 => {
                assert_eq!(id, last + 1);
                if tail && consumed < count {
                    assert!(a + 16 * (id + 1) <= guide + step * consumed);
                }
                assert!(a + 16 * (id + 1) <= top);
                last = id;
                mem.access(a + 16 * id, 16, 1);
                if op == 1 {
                    if late {
                        assert_eq!(p, pos_a);
                        mem.access(a + 16 * pos_a, 4, 1);
                        pos_a = id;
                    } else {
                        mem.access(a + 16 * p, 4, 1);
                        mem.access(a + 16 * z, 4, 1);
                    }
                } else {
                    mem.access(a + 16 * neg_a, 4, 1);
                    if neg_a == 0 {
                        head_a = id;
                    }
                    neg_a = id;
                }
                if op == 2 {
                    mem.access(a + 16 * pos_b + 4, 4, 1);
                    if pos_b == 0 {
                        fhead = id;
                    }
                    pos_b = id;
                } else {
                    mem.access(a + 16 * neg_b + 4, 4, 1);
                    if neg_b == 0 {
                        head_b = id;
                    }
                    neg_b = id;
                }
            }
            4 => {
                assert!(id == neg_a && id == neg_b);
                mem.access(a + 16 * id + 8, 4, 1);
            }
            5 => {
                mem.access(h + 16 * q, 16, 1);
                mem.access(a + 16 * pos_b + 4, 4, 1);
                if pos_b == 0 {
                    fhead = id;
                }
                pos_b = id;
            }
            6 => mem.access(h + 16 * id, 8, 1),
            _ => unreachable!(),
        }
    }
    assert_eq!(last, seq.slots);
    if mask > 0 {
        assert_eq!(units, ns.div_ceil(mask));
    }
    if step == 0 && mask == 0 {
        assert_eq!((raw_read, issued), (ns, ns));
    }
    let last_a = if late { pos_a } else { ns };
    for v in [0, head_a, head_b, neg_a, neg_b, 1, last_a, fhead, pos_b] {
        mem.access(a + 16 * v, 16, 1);
    }
    for c in 0..256 {
        mem.access(bounds + 4 * c, 4, 2);
    }
    for &(first, end, c) in &file.ranges {
        mem.access(b + 4 * c, 4, 2);
        for j in first.saturating_sub(1)..(end + 1).min(ns) {
            if file.f[j as usize][4] & 255 == c {
                mem.access(h + 16 * j, 16, 2);
            }
        }
    }
    let mut costs = [0; 6];
    costs[..3].copy_from_slice(&mem.0.misses);
    costs[3..].copy_from_slice(&mem.1.misses);
    costs
}

fn main() {
    let data = original();
    let events = std::fs::read(std::env::args().nth(2).unwrap()).unwrap();
    let (v, suffix) = events.as_chunks::<4>();
    assert!(suffix.is_empty());
    let mut input = v.iter().copied().map(u32::from_le_bytes);
    let mut schedules = Vec::new();
    for _ in &data {
        let pair: [Schedule; 2] = std::array::from_fn(|_| {
            let count = input.next().unwrap();
            let slots = input.next().unwrap();
            let ng = input.next().unwrap();
            let op = (0..count)
                .map(|_| std::array::from_fn(|_| input.next().unwrap()))
                .collect();
            Schedule { slots, ng, op }
        });
        schedules.push(pair);
    }
    assert!(input.next().is_none());
    println!("mode\talign\twarm\tL1\tF1\tD1\tL2\tF2\tD2");
    for align in [[0, 0, 0], [16, 336, 928], [32, 976, 2880]] {
        for warm in [false, true] {
            for mode in [
                "control",
                "base",
                "eager3",
                "eager2",
                "commit3",
                "commit2",
                "ordinal",
                "ord16",
                "pwidth",
                "pwidth_top",
                "mask16",
                "mask32",
                "mask64",
                "raw",
                "late",
                "late_top",
            ] {
                let mut total = [0; 6];
                for (file, pair) in data.iter().zip(&schedules) {
                    let cost = match mode {
                        "control" => model(std::slice::from_ref(file), align, "direct4", warm),
                        "base" => trial(file, &pair[0], "inner3", align, warm).unwrap().0,
                        _ => eager(file, &pair[1], mode, align, warm),
                    };
                    for k in 0..6 {
                        total[k] += cost[k];
                    }
                }
                print!("{mode}\t{}\t{}", align[0], warm as u32);
                for value in total {
                    print!("\t{value}");
                }
                println!();
            }
        }
    }
}
