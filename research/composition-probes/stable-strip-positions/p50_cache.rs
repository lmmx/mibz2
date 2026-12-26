// P50. Artificial addresses only. Shared L and D loops with P39.
#[derive(Clone, Copy)]
struct Gap {
    x: u32,
    w: u32,
    id: u32,
    ord: u32,
}
#[derive(Default)]
struct Counts {
    eligible: usize,
    queries: usize,
    lost: usize,
    over: usize,
    beyond: usize,
    groups: usize,
    matches: usize,
    stale: usize,
    charged: usize,
    sum_records: usize,
    misses: [usize; 6],
}

fn splice(mem: &mut Cache, a: u32, g: &[Gap], first: usize, last: usize, id: u32, prev: u32) {
    mem.access(a + 16 * g[first].id + 4, 4, 1);
    mem.access(a + 16 * g[last].id + 4, 4, 1);
    mem.access(a + 16 * prev + 4, 4, 1);
    mem.access(a + 16 * g[last + 1].id + 4, 4, 1);
    mem.access(a + 16 * id, 16, 1);
}

fn trace(data: &[Block], align: [u32; 3], param: &str, warm: bool, eager: bool) -> Counts {
    let [h, r, b] = align;
    let raw = r + (1 << 22);
    let b = b + (2 << 22);
    let mut totals = Counts::default();
    for block in data {
        let m = block.m;
        let ns = block.l.len() as u32;
        let a = h + 20 * ns;
        let img = h;
        let area = 16 * (3 * ns + 3);
        let extra = (4 * m).saturating_sub(20 * ns + area);
        let table = if param.contains("4096") {
            4096
        } else if param.contains("2048") {
            2048
        } else {
            0
        };
        let need = if table != 0 {
            table * 8
        } else if param == "tail" {
            ns * 8
        } else {
            0
        };
        let ok = extra >= need;
        let mode = if ok { param } else { "base" };
        let active = mode != "base";
        let thin = matches!(mode, "compact" | "ordinal");
        let stride = if thin { 12 } else { 16 };
        let entry = if matches!(mode, "word" | "excess") {
            4
        } else {
            8
        };
        let guide = if need > 0 {
            a + area
        } else if mode == "guarded" {
            a + area - 8 * ns
        } else {
            h + stride * ns
        };
        if active {
            totals.eligible += 1;
            assert!(guide + entry * (if table == 0 { ns } else { table }) <= a + area + extra);
            assert!(guide + entry * ns <= a || guide >= a + 16 * (2 * ns + 2));
        }
        let mut mem = Cache(Level::new(32), Level::new(256));
        if warm {
            mem.access(raw, 12 * ns, 0);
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
        let mut last = 0;
        let mut tail = 0;
        let mut g = Vec::new();
        let mut lut = vec![usize::MAX; table as usize];
        if active && table != 0 {
            mem.access(guide, 8 * table, 0);
        }
        let mut lo = 0;
        for &[id, ord, _, k, tag] in &block.l {
            let [x, _, w] = block.details[ord as usize];
            let c = tag & 255;
            mem.access(raw + 12 * ord, 12, 0);
            while fb < tag >> 8 {
                mem.access(first + 4 * fb, 4, 0);
                mem.access(retained + 4 * fb, 4, 0);
                mem.access(cursor + 4 * fb, 4, 0);
                mem.access(bounds + 4 * fb, 4, 0);
                fb += 1;
            }
            assert_eq!(last + 1 < id, lo < x);
            if last + 1 < id {
                mem.access(a + 16 * (last + 1), 16, 0);
                mem.access(a + 16 * tail + 4, 4, 0);
                tail = last + 1;
                let q = g.len() as u32;
                let gap = Gap {
                    x,
                    w: x - lo,
                    id: tail,
                    ord,
                };
                assert_eq!(ord, tail - 1 - q);
                if ord - q >= 4096 {
                    totals.over += 1;
                }
                if active {
                    let ix = if table == 0 {
                        q
                    } else {
                        let slot = (x >> 4) & (table - 1);
                        lut[slot as usize] = q as usize;
                        slot
                    };
                    mem.access(guide + entry * ix, entry, 0);
                }
                g.push(gap);
            }
            mem.access(a + 16 * id, 16, 0);
            last = id;
            mem.access(cursor + 4 * c, 4, 0);
            mem.access(b + 4 * c, 4, 0);
            mem.access(img + stride * k, stride, 0);
            lo = x + w;
        }
        while fb < 256 {
            mem.access(first + 4 * fb, 4, 0);
            mem.access(retained + 4 * fb, 4, 0);
            mem.access(cursor + 4 * fb, 4, 0);
            mem.access(bounds + 4 * fb, 4, 0);
            fb += 1;
        }
        if last < block.domain {
            mem.access(a + 16 * block.domain, 16, 0);
            mem.access(a + 16 * tail + 4, 4, 0);
            tail = block.domain;
            g.push(Gap {
                x: block.n,
                w: block.n - lo,
                id: tail,
                ord: ns,
            });
        }
        let ni = block.nodes - block.domain;
        let mut num = 0;
        let mut prior = None;
        let mut prev_group = None;
        let mut q = 0;
        let mut head = 0;
        let mut pred = 0;
        let mut before = 0;
        let mut local = 0;
        last = block.domain;
        for &[id, ord, rank, k, _] in &block.f {
            let [_, y, _] = block.details[ord as usize];
            let pos = img + stride * k;
            mem.access(pos, 8, 1);
            if rank > before {
                let mut chosen = None;
                let mut next = 0;
                if active {
                    totals.queries += 1;
                    let follow = mode.starts_with("next") && prior.is_some();
                    if follow {
                        let z: usize = prior.unwrap();
                        q = z + 1;
                        mem.access(a + 16 * g[z].id + 4, 4, 1);
                    } else if table != 0 {
                        let loc = (y >> 4) & (table - 1);
                        q = lut[loc as usize];
                        mem.access(guide + 8 * loc, 8, 1);
                    }
                    if q < g.len() && g[q].ord < ns {
                        let f = g[q];
                        let addr = guide + entry * q as u32;
                        let stale = mode == "guarded" && addr < a + 16 * (last + 1);
                        let bad = mode == "excess" && f.ord - q as u32 >= 4096;
                        if stale {
                            totals.stale += 1;
                        }
                        if bad {
                            totals.beyond += 1;
                        }
                        if !stale {
                            if table == 0 {
                                mem.access(addr, entry, 1);
                            }
                            if mode == "word" || table != 0 {
                                mem.access(raw + 12 * f.ord, 4, 1);
                            }
                            if mode == "excess" || follow {
                                mem.access(a + 16 * f.id + 8, 4, 1);
                            }
                        }
                        if f.x == y
                            && f.w == rank - before
                            && q != 0
                            && q + 1 < g.len()
                            && num + 1 < ni
                        {
                            if !stale && !bad {
                                chosen = Some(q);
                            } else {
                                totals.lost += 1;
                            }
                        }
                        next = q + usize::from(f.x <= y) + usize::from(f.x < y);
                        next = next.min(g.len() - 1);
                    } else if table == 0 {
                        next = q;
                    }
                }
                let joined = matches!((prior,chosen),(Some(z),Some(t)) if z+1==t);
                if !joined {
                    if let Some(z) = prior {
                        if !eager {
                            last += 1;
                            splice(&mut mem, a, &g, head, z, last, pred);
                        }
                        prev_group = Some((z, last));
                    }
                }
                if let Some(j) = chosen {
                    local += 1;
                    if !joined {
                        head = j;
                        pred = match prev_group {
                            Some((z, h)) if z + 1 == j => h,
                            _ => g[j - 1].id,
                        };
                        totals.groups += 1;
                        if eager {
                            last += 1;
                        }
                    }
                    let node = g[j].id;
                    mem.access(a + 16 * (node - 1), 4, 1);
                    mem.access(a + 16 * (node + 1), 4, 1);
                    if eager {
                        splice(&mut mem, a, &g, head, j, last, pred);
                    }
                } else {
                    last += 1;
                    mem.access(a + 16 * last, 16, 1);
                    mem.access(a + 16 * tail + 4, 4, 1);
                    tail = last;
                }
                num += 1;
                q = next;
                prior = chosen;
            }
            mem.access(pos, stride, 1);
            mem.access(a + 16 * tail + 4, 4, 1);
            tail = id;
            before = rank;
        }
        if let Some(z) = prior {
            if !eager {
                last += 1;
                splice(&mut mem, a, &g, head, z, last, pred);
            }
        }
        if before < m {
            last += 1;
            mem.access(a + 16 * last, 16, 1);
            mem.access(a + 16 * tail + 4, 4, 1);
            tail = last;
            num += 1;
        }
        assert_eq!(num, ni);
        assert!(last <= block.nodes && last > block.domain);
        if !active {
            assert_eq!(last, block.nodes);
        }
        for id in [0, block.domain + 1, last, 1, block.domain, tail] {
            mem.access(a + 16 * id, 16, 1);
        }
        for c in 0..256 {
            mem.access(bounds + 4 * c, 4, 2);
        }
        for &(first, end, c) in &block.ranges {
            mem.access(b + 4 * c, 4, 2);
            for j in first.saturating_sub(1)..(end + 1).min(ns) {
                if block.f[j as usize][4] & 255 != c {
                    continue;
                }
                mem.access(img + stride * j, stride, 2);
                if mode == "ordinal" {
                    let ord = block.f[j as usize][1];
                    mem.access(raw + 12 * ord, 12, 2);
                } else if j + 1 < ns && thin {
                    mem.access(img + stride * (j + 1), 8, 2);
                }
            }
        }
        totals.matches += local;
        totals.charged += (block.nodes - last) as usize;
        totals.sum_records += g.len();
        for i in 0..3 {
            totals.misses[i] += mem.0.misses[i];
            totals.misses[i + 3] += mem.1.misses[i];
        }
    }
    totals
}

struct Block {
    m: u32,
    n: u32,
    nodes: u32,
    domain: u32,
    l: Vec<Row>,
    f: Vec<Row>,
    ranges: Vec<(u32, u32, u32)>,
    details: Vec<[u32; 3]>,
}

fn main() {
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let extra = std::fs::read(std::env::args().nth(2).unwrap()).unwrap();
    let (v, suffix) = file.as_chunks::<4>();
    let (ext, odd) = extra.as_chunks::<4>();
    assert!(suffix.is_empty() && odd.is_empty());
    let mut input = v.iter().copied().map(u32::from_le_bytes);
    let mut coords = ext.iter().copied().map(u32::from_le_bytes);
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
        let n = coords.next().unwrap();
        assert_eq!(coords.next(), Some(count));
        let details = (0..count)
            .map(|_| std::array::from_fn(|_| coords.next().unwrap()))
            .collect();
        data.push(Block {
            m,
            n,
            nodes,
            domain,
            l,
            f,
            ranges,
            details,
        });
    }
    assert!(coords.next().is_none() && data.len() == 117);
    println!("mode\teager\talign\twarm\teligible\tqueries\tstale\tlost\tover\tbeyond\tgroups\tmatches\tjoined\tG\tL1\tF1\tD1\tL2\tF2\tD2");
    for mode in [
        "base", "word", "excess", "compact", "ordinal", "tail", "guarded", "fold2048", "fold4096",
        "next2048", "next4096",
    ] {
        for eager in [false, true] {
            for align in [[0, 0, 0], [16, 336, 928], [32, 976, 2880]] {
                for warm in [true, false] {
                    let c = trace(&data, align, mode, warm, eager);
                    print!(
                        "{mode}\t{}\t{}\t{}",
                        eager as usize, align[0], warm as usize
                    );
                    for k in [
                        c.eligible,
                        c.queries,
                        c.stale,
                        c.lost,
                        c.over,
                        c.beyond,
                        c.groups,
                        c.matches,
                        c.charged,
                        c.sum_records,
                    ] {
                        print!("\t{k}");
                    }
                    for v in c.misses {
                        print!("\t{v}");
                    }
                    println!();
                }
            }
        }
    }
}
