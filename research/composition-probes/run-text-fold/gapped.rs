//! K census. Dense ranks only check coverage and count visits.
//! In the sparse recurrence a class is *local* to an adjacent block.
//! Separate names across holes cannot hide a qualifying doubled interval.
use super::Run;
#[derive(Clone, Copy)]
struct Atom {
    a: i32,
    b: i32,
    d: i32,
    key: u32,
}
fn trim(table: &[Atom], w: i32, g: i32, out: &mut Vec<Atom>) {
    out.clear();
    let mut i = 0;
    let mut name = 0;
    while i < table.len() {
        let mut j = i + 1;
        while j < table.len() && table[j - 1].b == table[j].a && table[j].key == table[i].key {
            assert!(table[j - 1].d < table[j].d);
            j += 1;
        }
        let mut top = i;
        let mut last = i;
        for k in i..j {
            while top < j && table[top].d - table[k].d <= g {
                top += 1
            }
            if table[top - 1].b - table[k].a >= w && top > last {
                if last == i || last < k {
                    name += 1
                }
                for z in &table[last.max(k)..top] {
                    out.push(Atom { key: name, ..*z })
                }
                last = top;
            }
        }
        i = j
    }
}
fn square(v: &[Atom], out: &mut Vec<Atom>) {
    out.clear();
    let mut prev = (0, 0, -1);
    let mut name = 0;
    for &x in v {
        let i = v.partition_point(|z| z.b <= x.a + x.d);
        for &y in &v[i..] {
            if y.a >= x.b + x.d {
                break;
            }
            let a = x.a.max(y.a - x.d);
            let b = x.b.min(y.b - x.d);
            if prev != (x.key, y.key, a) {
                name += 1
            }
            out.push(Atom {
                a,
                b,
                d: x.d + y.d,
                key: name,
            });
            prev = (x.key, y.key, b)
        }
    }
}
#[derive(Default)]
struct Counts {
    nodes: usize,
    queries: usize,
    contacts: usize,
    groups: usize,
    letters: usize,
    packets: usize,
    splinter: usize,
    transitions: usize,
    peaks: usize,
    maximum: usize,
}
fn census(raw: &[Atom], seq: &[u32], id: usize, w: i32, g: i32) {
    let n = seq.len();
    let mut v = Vec::new();
    trim(raw, w, g, &mut v);
    let mut temp = Vec::new();
    let mut cap = vec![1u8; n];
    let mut c = Counts::default();
    for e in 0..=6 {
        let step = 1usize << e;
        c.nodes += v.len();
        let mut key = 0;
        let mut last = 0;
        let mut area = 0;
        c.maximum = c.maximum.max(v.len());
        for &z in &v {
            let a = z.a + z.d;
            let fresh = z.key != key;
            if fresh {
                key = z.key;
                c.groups += 1;
                c.letters += step;
            }
            let need = if fresh || a >= last {
                z.b - z.a
            } else {
                z.b + z.d - last
            };
            if need > 0 {
                let inc = (need + 63) / 64;
                c.packets += inc as usize;
                last = z.b + z.d + inc * 64 - need;
            } else if !fresh {
                c.splinter += 1;
            }
            area += (z.b - z.a) as usize;
            if e > 0 {
                cap[z.a as usize..z.b as usize].fill(step as u8)
            }
        }
        if e == 4 || e == 6 {
            let (mut visits, mut single, mut long, mut longarea) = (0, 0, 0, 0);
            let mut i = 0;
            while i < n {
                let h = (cap[seq[i] as usize] as usize).min(n - i);
                visits += 1;
                single += usize::from(h == 1);
                if h > 16 {
                    long += 1;
                    longarea += h
                }
                i += h;
            }
            let row = [
                id,
                w as usize,
                g as usize,
                step,
                n,
                raw.len(),
                v.len(),
                area,
                c.nodes,
                c.queries,
                c.contacts,
                c.groups,
                c.letters,
                c.packets,
                c.splinter,
                c.transitions,
                c.peaks,
                c.maximum,
                visits,
                single,
                long,
                longarea,
            ];
            println!("{}", row.map(|v| v.to_string()).join(","));
        }
        if e == 6 {
            break;
        }
        c.queries += v.len();
        square(&v, &mut temp);
        c.contacts += temp.len();
        c.peaks = c.peaks.max(v.len() + temp.len());
        trim(&temp, w, g, &mut v);
        c.transitions += temp.len() - v.len();
    }
}
pub fn header() {
    println!("id,b,g,depth,n,r,last,coverage,nodes,queries,contacts,groups,letters,packets,splinter,rejected,peak,maximum,visits,single,long,area")
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let n: usize = r.iter().map(|a| a.w).sum();
    let mut raw: Vec<_> = r
        .iter()
        .map(|z| Atom {
            a: z.t as i32,
            b: (z.t + z.w) as i32,
            d: z.s as i32 - z.t as i32,
            key: z.c as u32 + 1,
        })
        .collect();
    raw.sort_unstable_by_key(|z| z.a);
    // Control only. The sparse constructor never sees f or seq.
    let mut f = vec![0u32; n];
    for a in r {
        for i in 0..a.w {
            f[a.t + i] = (a.s + i) as u32
        }
    }
    let mut seq = Vec::with_capacity(n);
    let mut x = p as u32;
    for _ in 0..n {
        seq.push(x);
        x = f[x as usize];
        if x as usize == p {
            break;
        }
    }
    assert_eq!(seq.len(), n);
    for g in [0, 4, 32, 256, 900000] {
        for b in [8, 16, 32, 64, 128] {
            census(&raw, &seq, id, b, g)
        }
    }
}
