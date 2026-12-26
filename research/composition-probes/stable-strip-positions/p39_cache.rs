// P39. Append after P26 Level and Cache definitions. All addresses are artificial.
struct Block {
    m: u32,
    nodes: u32,
    domain: u32,
    l: Vec<Row>,
    f: Vec<Row>,
    ranges: Vec<(u32, u32, u32)>,
}
fn model(data: &[Block], align: [u32; 3], mode: &str, warm: bool) -> [usize; 6] {
    let [h, r, b] = align;
    let r = r + (1 << 22);
    let b = b + (2 << 22);
    let old = mode == "old" || mode == "width";
    let after = mode == "after";
    let packed_write = matches!(mode, "high" | "highcol" | "high4" | "sparse");
    let width = matches!(
        mode,
        "width" | "ordinal" | "triple" | "column" | "packed" | "high4"
    );
    let column = mode == "column" || mode == "highcol";
    let stride = match mode {
        "triple" | "high" => 12,
        "high4" | "direct4" => 16,
        _ => 8,
    };
    let mut totals = [0; 6];
    for block in data {
        let m = block.m;
        let ns = block.l.len() as u32;
        let a = h + 20 * ns;
        let raw = if old { h } else { r };
        let img = if old { h + 12 * ns } else { h };
        let side = img + 8 * ns;
        let mut mem = Cache(Level::new(32), Level::new(256));
        if warm {
            mem.access(raw, 12 * ns, 0);
            mem.0.misses = [0; 3];
            mem.1.misses = [0; 3];
        }
        let state = if packed_write { 8 } else { 4 };
        let cursor = b + 1024;
        let first = cursor + 256 * state;
        let retained = first + 1024;
        let bounds = retained + 1088;
        mem.access(b, 1024 + 256 * state, 0);
        mem.access(a, 16, 0);
        let mut fb = 0;
        let mut last = 0;
        let mut tail = 0;
        for &[id, ord, _, k, tag] in &block.l {
            let c = tag & 255;
            mem.access(raw + 12 * ord, 12, 0);
            while fb < tag >> 8 {
                mem.access(first + 4 * fb, 4, 0);
                mem.access(retained + 4 * fb, 4, 0);
                if !old && !after {
                    mem.access(cursor + state * fb, state, 0);
                    mem.access(bounds + 4 * fb, 4, 0);
                }
                fb += 1;
            }
            if last + 1 < id {
                mem.access(a + 16 * (last + 1), 16, 0);
                mem.access(a + 16 * tail + 4, 4, 0);
                tail = last + 1;
            }
            mem.access(a + 16 * id, 16, 0);
            last = id;
            mem.access(cursor + state * c, state, 0);
            mem.access(b + 4 * c, 4, 0);
            mem.access(img + stride * k, stride, 0);
            if mode == "highcol" {
                mem.access(side + 4 * k, 4, 0);
            }
        }
        while fb < 256 {
            mem.access(first + 4 * fb, 4, 0);
            mem.access(retained + 4 * fb, 4, 0);
            if !old && !after {
                mem.access(cursor + state * fb, state, 0);
                mem.access(bounds + 4 * fb, 4, 0);
            }
            fb += 1;
        }
        if last < block.domain {
            mem.access(a + 16 * block.domain, 16, 0);
            mem.access(a + 16 * tail + 4, 4, 0);
            tail = block.domain;
        }
        last = block.domain;
        let mut before = 0;
        for &[id, _, rank, k, _] in &block.f {
            let pos = img + stride * k;
            mem.access(pos, 8, 1);
            if rank > before {
                last += 1;
                mem.access(a + 16 * last, 16, 1);
                mem.access(a + 16 * tail + 4, 4, 1);
                tail = last;
            }
            if width {
                mem.access(a + 16 * id + 4, 8, 1);
            }
            if column && mode == "column" {
                mem.access(side + 4 * k, 4, 1);
            }
            if width && mode != "width" || mode == "direct4" {
                mem.access(pos, if mode == "direct4" { 16 } else { 8 }, 1);
            }
            mem.access(a + 16 * tail + 4, 4, 1);
            tail = id;
            before = rank;
        }
        if before < m {
            last += 1;
            mem.access(a + 16 * last, 16, 1);
            mem.access(a + 16 * tail + 4, 4, 1);
            tail = last;
        }
        assert_eq!(last, block.nodes);
        for id in [0, block.domain + 1, last, 1, block.domain, tail] {
            mem.access(a + 16 * id, 16, 1);
        }
        if after {
            mem.access(cursor, 2048, 2);
            for &[_, ord, _, k, tag] in &block.l {
                mem.access(raw + 12 * ord, 12, 2);
                mem.access(cursor + 8 * (tag & 255), 8, 2);
                mem.access(side + 12 * k, 12, 2);
            }
        }
        if !old {
            for c in 0..256 {
                mem.access(bounds + 4 * c, 4, 2);
            }
            for &(first, end, c) in &block.ranges {
                mem.access(b + 4 * c, 4, 2);
                for j in first.saturating_sub(1)..(end + 1).min(ns) {
                    if block.f[j as usize][4] & 255 != c {
                        continue;
                    }
                    if after {
                        mem.access(side + 12 * j, 12, 2);
                        continue;
                    }
                    mem.access(img + stride * j, stride, 2);
                    if column {
                        mem.access(side + 4 * j, 4, 2);
                    }
                    if matches!(mode, "ordinal" | "high" | "highcol" | "sparse") {
                        let ord = block.f[j as usize][1];
                        mem.access(raw + 12 * ord, 12, 2);
                    } else if j + 1 < ns && !matches!(mode, "high4" | "direct4") {
                        mem.access(img + stride * (j + 1), 8, 2);
                    }
                }
            }
        }
        for i in 0..3 {
            totals[i] += mem.0.misses[i];
            totals[i + 3] += mem.1.misses[i];
        }
    }
    totals
}

fn main() {
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let (v, suffix) = file.as_chunks::<4>();
    assert!(suffix.is_empty());
    let mut input = v.iter().copied().map(u32::from_le_bytes);
    let mut data = Vec::new();
    while let Some(count) = input.next() {
        let m = input.next().unwrap();
        let nodes = input.next().unwrap();
        let domain = input.next().unwrap();
        let nr = input.next().unwrap();
        let l: Vec<Row> = (0..count)
            .map(|_| std::array::from_fn(|_| input.next().unwrap()))
            .collect();
        let mut f = l.clone();
        f.sort_unstable_by_key(|r| r[3]);
        let ranges = (0..nr)
            .map(|_| {
                (
                    input.next().unwrap(),
                    input.next().unwrap(),
                    input.next().unwrap(),
                )
            })
            .collect();
        data.push(Block {
            m,
            nodes,
            domain,
            l,
            f,
            ranges,
        });
    }
    assert_eq!(data.len(), 117);
    println!("mode\talign\twarm\tL1\tF1\tD1\tL2\tF2\tD2");
    for mode in [
        "old", "width", "ordinal", "triple", "column", "high", "highcol", "high4", "direct4",
        "packed", "after", "sparse",
    ] {
        for align in [[0, 0, 0], [16, 336, 928], [32, 976, 2880]] {
            for warm in [true, false] {
                let costs = model(&data, align, mode, warm);
                print!("{mode}\t{}\t{}", align[0], warm as usize);
                for c in costs {
                    print!("\t{c}");
                }
                println!();
            }
        }
    }
}
