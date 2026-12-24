//! L census. Dense owner index only in this oracle. Every action moves
//! a subset of current rows. No assumption that its holes are unoccupied.
use super::Run;
#[derive(Clone, Copy)]
struct Arc {
    s: usize,
    e: usize,
    t: usize,
    c: usize,
    mask: u64,
}
fn low(k: usize) -> u64 {
    if k >= 64 {
        !0
    } else {
        (1u64 << k) - 1
    }
}
fn dep(mut a: u64, mut bits: u64) -> u64 {
    let mut r = 0;
    while a != 0 {
        let bit = bits & bits.wrapping_neg();
        r |= bit & 0u64.wrapping_sub(a & 1);
        a >>= 1;
        bits ^= bit;
    }
    r
}
#[derive(Default)]
struct Work {
    ports: usize,
    arcs: usize,
    mixed: usize,
    holes: usize,
    missing: usize,
    roots: usize,
    steps: usize,
    draws: usize,
    masked: usize,
    whole: usize,
    scattered: usize,
    deep: usize,
    seed: usize,
    exits: usize,
    splits: usize,
    live: usize,
    biggest: usize,
    words: usize,
    actions: usize,
    void: usize,
    letters: usize,
    area: usize,
    ybits: usize,
    mass: usize,
    unique: usize,
    probes: usize,
}
#[derive(Default, Clone, Copy)]
struct Prefix {
    previous: usize,
    c: usize,
    id: usize,
    arc: usize,
}
#[derive(Clone, Copy)]
struct Front {
    x: usize,
    mask: u64,
    len: usize,
    name: usize,
}
struct Field {
    v: Vec<Arc>,
    owner: Vec<u32>,
    roots: Vec<(usize, usize)>,
    m: usize,
    a: usize,
    g: usize,
    u: usize,
    non: usize,
}
fn partition(r: &[Run], n: usize, t: usize, merge: bool) -> Field {
    let mut v: Vec<Arc> = Vec::new();
    let mut owner = vec![0u32; n];
    let mut i = 0;
    let (mut m, mut a, mut g, mut u, mut non) = (0, 0, 0, 0, 0);
    let mut roots = Vec::new();
    while i < r.len() {
        let z = r[i];
        let mut j = i + 1;
        while merge && j < r.len() && r[j].c == z.c && r[j].s + r[j].w <= z.s + 64 {
            j += 1
        }
        let end = r[j - 1].t + r[j - 1].w;
        if end - z.t >= t {
            let mut mask = 0u64;
            a += 1;
            if j > i + 1 {
                u += 1;
                for y in &r[i..j] {
                    mask |= low(y.w) << (y.s - z.s)
                }
                assert_eq!(mask.count_ones() as usize, end - z.t)
            }
            v.push(Arc {
                s: z.t,
                e: end,
                t: z.s,
                c: z.c as usize,
                mask,
            });
        } else {
            non += j - i;
            for y in &r[i..j] {
                roots.push((y.s, y.s + y.w))
            }
            if let Some(x) = v.last_mut().filter(|x| x.c == 256) {
                x.e = end
            } else {
                g += 1;
                v.push(Arc {
                    s: z.t,
                    e: end,
                    t: m,
                    c: 256,
                    mask: 0,
                })
            }
            m += end - z.t;
        }
        owner[z.t..end].fill((v.len() - 1) as u32);
        i = j;
    }
    roots.sort_unstable();
    Field {
        v,
        owner,
        roots,
        m,
        a,
        g,
        u,
        non,
    }
}
fn origins(f: &Field, skip: bool) -> Vec<Front> {
    let mut fronts = Vec::new();
    let mut base = 0;
    let mut buf = 0u64;
    for &(mut s, t) in &f.roots {
        while s < t {
            if buf != 0
                && (s - base >= 64 || (!skip && s != base + 64 - buf.leading_zeros() as usize))
            {
                fronts.push(Front {
                    x: base,
                    mask: buf,
                    len: 0,
                    name: 1,
                });
                buf = 0;
            }
            if buf == 0 {
                base = s
            }
            let end = t.min(base + 64);
            buf |= low(end - s) << (s - base);
            s = end;
        }
    }
    if buf != 0 {
        fronts.push(Front {
            x: base,
            mask: buf,
            len: 0,
            name: 1,
        })
    }
    fronts
}
fn count(f: &Field, p: usize, skip: bool) -> Work {
    let mut w = Work {
        ports: f.m,
        arcs: f.a,
        mixed: f.u,
        holes: f.g,
        missing: f.non,
        ..Work::default()
    };
    let mut roots = origins(f, skip);
    w.roots = roots.len();
    roots.reverse();
    let mut pre: Vec<Prefix> = Vec::new();
    let mut marked = None;
    let mut oid = 0usize;
    let mut current = 0;
    // While one branch runs, save the unused members of its parent.
    // Thus visits of a fixed depth are in increasing origin order.
    while let Some(mut z) = roots.pop() {
        loop {
            let first = z.mask.trailing_zeros() as usize;
            let lo = z.x + first;
            let j = f.owner[lo] as usize;
            let y = f.v[j];
            let usebits = z.mask & low(y.e - z.x);
            let a = usebits >> first;
            let width = a.count_ones() as usize;
            let left = z.mask ^ usebits;
            if p >= z.x && p - z.x < 64 && (usebits >> (p - z.x)) & 1 != 0 {
                assert!(marked.is_none());
                marked = Some((oid + (usebits & low(p - z.x)).count_ones() as usize, z.len));
            }
            w.probes += 1;
            if left != 0 {
                roots.push(Front { mask: left, ..z });
                w.splits += 1;
                w.live = w.live.max(roots.len());
            }
            if y.c == 256 {
                w.exits += 1;
                w.void += usize::from(z.len == 0);
                w.letters += z.len;
                w.mass += width * z.len;
                w.area += width * usize::from(z.len >= 16) * (z.len + 1);
                w.deep += width * usize::from(z.len >= 16);
                w.unique += usize::from(z.len > 0);
                w.ybits += usize::from(a & (a.wrapping_add(1)) != 0);
                w.biggest = w.biggest.max(z.len);
                if let Some((o, l)) = marked {
                    if o >= oid && o < oid + width {
                        current += 1;
                        w.seed = z.len - l;
                        if w.seed > 0 {
                            w.deep -= usize::from(z.len >= 16);
                            w.area -= (z.len + 1) * usize::from(z.len >= 16);
                            for q in [l + 1, w.seed] {
                                w.deep += usize::from(q > 16);
                                w.area += q * usize::from(q > 16)
                            }
                        }
                    }
                }
                oid += width;
                break;
            }
            w.steps += 1;
            w.whole += usize::from(width == y.e - y.s);
            w.scattered += usize::from(a & (a.wrapping_add(1)) != 0);
            if z.len == pre.len() {
                pre.push(Prefix::default())
            }
            let prev = &mut pre[z.len];
            if prev.previous != z.name || prev.c != y.c {
                w.words += 1;
                w.actions += 1;
                *prev = Prefix {
                    previous: z.name,
                    c: y.c,
                    id: w.words,
                    arc: j,
                };
            } else if prev.arc != j {
                assert!(prev.arc < j);
                w.actions += 1;
                prev.arc = j;
            }
            let (x, mask) = if y.mask == 0 {
                (y.t + lo - y.s, a)
            } else {
                w.masked += 1;
                let m = a << (lo - y.s);
                w.draws += usize::from(m != low(y.e - y.s));
                (y.t, dep(m, y.mask))
            };
            z = Front {
                x,
                mask,
                len: z.len + 1,
                name: prev.id,
            };
        }
    }
    if w.ports + w.mass == f.owner.len() {
        assert_eq!(current, 1)
    }
    assert_eq!(oid, w.ports);
    assert_eq!(w.probes, w.steps + w.exits);
    assert_eq!(w.exits, w.roots + w.splits);
    assert!(
        w.words <= w.actions && w.actions <= w.steps && w.steps <= w.letters && w.letters <= w.mass
    );
    w
}
pub fn header() {
    println!("id,t,merge,skip,n,r,m,arcs,mixed,holes,missing,roots,steps,masked,draws,whole,scattered,exits,splits,live,biggest,words,actions,void,letters,deep,area,ybits,mass,positive,probes,seed")
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let mut a = r.to_vec();
    a.sort_unstable_by_key(|x| x.t);
    let n: usize = r.iter().map(|x| x.w).sum();
    for t in [2, 4, 8, 16, 32] {
        for merge in [false, true] {
            let f = partition(&a, n, t, merge);
            let mut old = None;
            for skip in [false, true] {
                let w = count(&f, p, skip);
                assert_eq!(w.mass + w.ports, n);
                if let Some(z) = old {
                    assert_eq!(z, (w.words, w.actions))
                }
                old = Some((w.words, w.actions));
                let row = [
                    id,
                    t,
                    merge as usize,
                    skip as usize,
                    n,
                    r.len(),
                    w.ports,
                    w.arcs,
                    w.mixed,
                    w.holes,
                    w.missing,
                    w.roots,
                    w.steps,
                    w.masked,
                    w.draws,
                    w.whole,
                    w.scattered,
                    w.exits,
                    w.splits,
                    w.live,
                    w.biggest,
                    w.words,
                    w.actions,
                    w.void,
                    w.letters,
                    w.deep,
                    w.area,
                    w.ybits,
                    w.mass,
                    w.unique,
                    w.probes,
                    w.seed,
                ];
                println!("{}", row.map(|v| v.to_string()).join(","))
            }
        }
    }
}
