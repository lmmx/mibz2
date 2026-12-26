// P55. A stream of nominal accesses from the already certified event ledger.
struct Schedule {
    slots: u32,
    ng: u32,
    op: Vec<Row>,
}

fn trial(
    file: &Block,
    seq: &Schedule,
    mode: &str,
    align: [u32; 3],
    warm: bool,
) -> Option<([usize; 6], u32)> {
    let [h, r, b] = align;
    let r = r + (1 << 22);
    let b = b + (2 << 22);
    let ns = file.l.len() as u32;
    let a = h + 20 * ns;
    let area = 16 * (3 * ns + 3);
    let top = a + area;
    let end = top.max(h + 4 * file.m);
    let words = match mode {
        "ordinal" => 1,
        "inner2" => 2,
        "inner3" | "tail" | "after" => 3,
        "inner4" => 4,
        "raw" => 0,
        _ => unreachable!(),
    };
    let step = 4 * words;
    let size = step * (ns + 1);
    let guide = match mode {
        "after" => top,
        "tail" => end - size,
        "ordinal" => h + 16 * ns,
        _ => top - size,
    };
    if mode == "after" && guide + size > end {
        return None;
    }
    let mut slack = area - 16 * (ns + 1);
    assert!(mode == "ordinal" || a + 16 * (ns + 1) <= guide);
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
        if old + 1 < id {
            if step != 0 {
                mem.access(guide + step * count, step, 0);
            }
            count += 1;
        }
        old = id;
        mem.access(a + 16 * (ord + 1), 16, 0);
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
        count += 1;
    }
    assert_eq!(count, seq.ng);
    let (mut neg_a, mut neg_b, mut pos_b) = (0, 0, 0);
    let (mut head_a, mut head_b, mut fhead) = (0, 0, 0);
    let mut raw_seen = 0;
    let mut last = ns;
    for &[op, id, q, p, z] in &seq.op {
        match op {
            0 => {
                if step > 4 {
                    mem.access(guide + step * id, step, 1);
                } else if step == 4 {
                    // The last G may be trailing, represented implicitly.
                    if q < ns {
                        mem.access(guide + step * id, step, 1);
                        mem.access(r + 12 * q, 4, 1);
                    }
                    if q > 0 {
                        mem.access(r + 12 * (q - 1), 12, 1);
                    }
                } else {
                    while raw_seen <= q && raw_seen < ns {
                        mem.access(r + raw_seen * 12, 12, 1);
                        raw_seen += 1;
                    }
                }
            }
            1..=3 => {
                assert_eq!(id, last + 1);
                let occupied = a + 16 * (id + 1);
                let available = if step <= 4 || q == count {
                    top
                } else {
                    top.min(guide + step * q)
                };
                if occupied > available {
                    return None;
                }
                slack = slack.min(available - occupied);
                last = id;
                mem.access(a + 16 * id, 16, 1);
                if op == 1 {
                    mem.access(a + 16 * p, 4, 1);
                    mem.access(a + 16 * z, 4, 1);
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
    if step == 0 && raw_seen < ns {
        mem.access(r + 12 * raw_seen, 12 * (ns - raw_seen), 1);
    }
    assert_eq!(last, seq.slots);
    for v in [0, head_a, head_b, neg_a, neg_b, 1, ns, fhead, pos_b] {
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
    Some((costs, slack / 4))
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
    print!("rule\tmode\talign\twarm\teligible\tslack");
    for suffix in ["old", "", "new"] {
        for label in ["L1", "F1", "D1", "L2", "F2", "D2"] {
            print!("\t{label}{suffix}");
        }
    }
    println!();
    for align in [[0, 0, 0], [16, 336, 928], [32, 976, 2880]] {
        for warm in [false, true] {
            let old: Vec<_> = data
                .iter()
                .map(|block| model(std::slice::from_ref(block), align, "direct4", warm))
                .collect();
            for (ix, rule) in ["X71", "X72"].iter().enumerate() {
                for mode in [
                    "inner2", "inner3", "inner4", "tail", "after", "ordinal", "raw",
                ] {
                    let mut result = [[0; 6]; 3];
                    let mut slack = u32::MAX;
                    let mut n = 0;
                    for ((file, pair), reference) in data.iter().zip(&schedules).zip(&old) {
                        let current = trial(file, &pair[ix], mode, align, warm);
                        let (p, observed) = if let Some((costs, free)) = current {
                            n += 1;
                            slack = slack.min(free);
                            (2, costs)
                        } else {
                            (1, *reference)
                        };
                        for k in 0..6 {
                            result[0][k] += reference[k];
                            result[p][k] += observed[k];
                        }
                    }
                    print!(
                        "{rule}\t{mode}\t{}\t{}\t{n}\t{slack}",
                        align[0], warm as u32
                    );
                    for t in result.into_iter().flatten() {
                        print!("\t{t}");
                    }
                    println!();
                }
            }
        }
    }
}
