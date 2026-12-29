#![forbid(unsafe_code)]
mod fixture;
use fixture::Block;
#[derive(Clone, Copy)]
struct Span {
    start: u32,
    end: u32,
    id: u32,
}
fn fill(list: &[Span], n: u32) -> Vec<Span> {
    let mut v = vec![];
    let mut z = 0;
    for &s in list {
        assert!(s.start >= z && s.end > s.start);
        if z < s.start {
            v.push(Span {
                start: z,
                end: s.start,
                id: 0,
            })
        }
        v.push(s);
        z = s.end;
    }
    if z < n {
        v.push(Span {
            start: z,
            end: n,
            id: 0,
        })
    }
    v
}
fn geometry(b: &Block) {
    let mut a = Vec::new();
    let mut z = 0;
    let mut first = b.rows.map(|n| {
        let p = z;
        z += n;
        p
    });
    let mut f = Vec::new();
    for (i, &[x, thin, w]) in b.strips.iter().enumerate() {
        let id = (i + 1) as u32;
        let key = (w & 255) as usize;
        let y = first[key] + thin;
        a.push(Span {
            start: x,
            end: x + (w >> 8),
            id,
        });
        f.push(Span {
            start: y,
            end: y + (w >> 8),
            id,
        });
        first[key] += w >> 8;
    }
    f.sort_unstable_by_key(|s| s.start);
    let (ta, tb) = (fill(&a, b.n), fill(&f, b.n));
    let (mut i, mut j) = (0, 0);
    let mut counts = [[0u64; 10]; 4];
    let mut mass = counts;
    while i < ta.len() {
        let (x, y) = (ta[i], tb[j]);
        let range = x.end.min(y.end) - x.start.max(y.start);
        assert!(range > 0);
        let kind = 2 * usize::from(x.id == 0) + usize::from(y.id == 0);
        let class = if x.start == y.start && x.end == y.end {
            0
        } else if x.start == y.start {
            if x.end < y.end {
                1
            } else {
                2
            }
        } else if x.end == y.end {
            if x.start > y.start {
                3
            } else {
                4
            }
        } else if x.start > y.start && x.end < y.end {
            5
        } else if x.start < y.start && x.end > y.end {
            6
        } else if x.start < y.start {
            7
        } else {
            8
        };
        counts[kind][class] += 1;
        mass[kind][class] += range as u64;
        if x.id != 0 && x.id == y.id {
            counts[kind][9] += 1;
            mass[kind][9] += range as u64;
        }
        if x.end <= y.end {
            i += 1;
        }
        if y.end <= x.end {
            j += 1;
        }
    }
    assert_eq!(j, tb.len());
    for (k, label) in ["SS", "SI", "GS", "GI"].iter().enumerate() {
        for (u, t) in [("contacts", counts), ("rows", mass)] {
            print!("{},{},{label},{u}", b.n, b.m);
            for c in t[k] {
                print!(",{c}");
            }
            println!()
        }
    }
}
fn main() {
    println!("n,m,kind,unit,equal,leftA,leftB,rightA,rightB,insideA,insideB,crossA,crossB,self");
    for b in fixture::load() {
        geometry(&b)
    }
}
