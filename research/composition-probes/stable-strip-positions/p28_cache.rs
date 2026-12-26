// Appended to the unmodified P26 cache model definitions by p28.py.
struct Block {
    nodes: u32,
    active: Vec<u32>,
    top: Vec<Row>,
    bottom: Vec<Row>,
}

fn producer(mem: &mut Cache, b: &Block, mode: &str, warm: bool, h: u32, buf: u32) {
    let mut read_bottom = || {
        let mut l = 0;
        let mut r = b.active.len();
        while l < r {
            mem.access(h + 16 * b.active[l], 16, 0);
            l += 1;
            if l < r {
                r -= 1;
                mem.access(h + 16 * b.active[r], 16, 0);
            }
        }
    };
    if warm {
        read_bottom();
    }
    if mode == "old" {
        read_bottom();
    }
    let mut live = 0;
    let mut before = u32::MAX;
    for (i, &[id, _, _, _, band]) in b.top.iter().enumerate() {
        if id <= b.nodes {
            live = id;
        }
        if before != band {
            mem.access(h + 16 * live, 16, 1);
        }
        match mode {
            "old" if before == band => (),
            "old" => mem.access(buf + 8 * band, 8, 2),
            "dense" => mem.access(buf + 8 * i as u32, 8, 2),
            "eight" => mem.access(buf + 8 * id, 8, 2),
            "twelve" => mem.access(buf + 12 * id, 12, 2),
            "moved" => mem.access(h + 16 * id, 16, 2),
            _ => unreachable!(),
        }
        before = band;
    }
}

fn consumer(mem: &mut Cache, b: &Block, mode: &str, pad: u32, q: u32, d: u32, buf: u32) {
    for (i, &[id, p, n, dst, _]) in b.bottom.iter().enumerate() {
        match mode {
            "dense" => mem.access(buf + 8 * i as u32, 8, 2),
            "eight" => mem.access(buf + 8 * id, 8, 2),
            "twelve" => mem.access(buf + 12 * id, 12, 2),
            "moved" => mem.access(buf + 16 * id, 16, 2),
            _ => unreachable!(),
        }
        let w = n.div_ceil(pad) * pad;
        for k in (0..w).step_by(8) {
            let step = (w - k).min(8);
            mem.access(q + 2 * (p + k), 2 * step, 0);
            mem.access(d + 4 * (dst + k), 4 * step, 1);
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let counts = std::fs::read_to_string(args.next().unwrap()).unwrap();
    let (v, suffix) = data.as_chunks::<4>();
    assert!(suffix.is_empty());
    let mut input = v.iter().copied().map(u32::from_le_bytes);
    let mut blocks = Vec::new();
    for c in counts.lines() {
        let nodes = c.parse::<u32>().unwrap();
        let count = input.next().unwrap();
        let top: Vec<Row> = (0..count)
            .map(|_| std::array::from_fn(|_| input.next().unwrap()))
            .collect();
        let mut bottom = top.clone();
        bottom.sort_unstable_by_key(|r| r[3]);
        let active = bottom
            .iter()
            .map(|r| r[0])
            .filter(|&id| id <= nodes)
            .collect();
        blocks.push(Block {
            nodes,
            active,
            top,
            bottom,
        });
    }
    assert_eq!(blocks.iter().map(|b| b.active.len()).sum::<usize>(), 392872);
    assert!(input.next().is_none());
    println!("mode\toffset\tphase\tt\tcold0\tcold1\tcold2\tlast0\tlast1\tlast2\tcharged");
    for [q, d, r] in [[0, 0, 0], [2, 16, 32], [456, 1504, 3320]] {
        for mode in ["old", "dense", "eight", "twelve", "moved"] {
            for (phase, t) in [("cold", 1), ("warm", 1)].into_iter().chain(
                [1, 16, 20, 24, 28, 32, 40, 48, 64]
                    .into_iter()
                    .map(|w| ("bottom", w)),
            ) {
                if phase == "bottom" && mode == "old" {
                    continue;
                }
                if t > 16 && mode != "eight" {
                    continue;
                }
                let mut totals = [0_usize; 6];
                for b in &blocks {
                    let mut mem = Cache(Level::new(32), Level::new(256));
                    if phase == "bottom" {
                        consumer(&mut mem, b, mode, t, q, d + (1 << 22), r + (2 << 22));
                    } else {
                        producer(
                            &mut mem,
                            b,
                            mode,
                            phase == "warm",
                            d + (1 << 22),
                            r + (2 << 22),
                        );
                    }
                    for i in 0..3 {
                        totals[i] += mem.0.misses[i];
                        totals[i + 3] += mem.1.misses[i];
                    }
                }
                let [i, j, k, x, y, z] = totals;
                // Bottom charge includes the descriptor and payload.
                // For producer ignore the pre-warm/old bottom entries.
                let tax = j + k + 4 * (y + z) + if phase == "bottom" { i + 4 * x } else { 0 };
                println!("{mode}\t{q}-{d}-{r}\t{phase}\t{t}\t{i}\t{j}\t{k}\t{x}\t{y}\t{z}\t{tax}");
            }
        }
    }
}
