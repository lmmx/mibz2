//! Geometry oracle, no text, no permutation expansion.
use super::Run;

#[derive(Clone, Copy, Debug)]
struct Arc {
    s: usize,
    t: usize,
    w: usize,
    l: usize,
}
#[derive(Clone, Copy, Default)]
struct Junction {
    a: usize,
    b: usize,
    one_in: usize,
    one_out: usize,
}
pub fn profile(r: &[Run], id: usize, open: bool) {
    let mut arcs: Vec<_> = r
        .iter()
        .map(|x| Arc {
            s: x.s,
            t: x.t,
            w: x.w,
            l: 1,
        })
        .collect();
    let mass: usize = arcs.iter().map(|x| x.w * x.l).sum();
    for round in 0..32 {
        let n: usize = arcs.iter().map(|x| x.w).sum();
        let mut image: Vec<_> = (0..arcs.len()).collect();
        image.sort_unstable_by_key(|&i| arcs[i].t);
        let mut domain = image.clone();
        domain.sort_unstable_by_key(|&i| arcs[i].s);
        let mut left = vec![0; arcs.len()];
        let mut right = vec![0; arcs.len()];
        let mut groups = Vec::new();
        let mut a = 0;
        let mut b = 0;
        while a < arcs.len() {
            let mut g = Junction::default();
            let mut u = 0;
            let mut v = 0;
            loop {
                if u <= v {
                    let i = image[a];
                    a += 1;
                    right[i] = groups.len();
                    u += arcs[i].w;
                    g.a += 1;
                    g.one_in = i
                }
                if v < u {
                    let i = domain[b];
                    b += 1;
                    left[i] = groups.len();
                    v += arcs[i].w;
                    g.b += 1;
                    g.one_out = i
                }
                if u == v {
                    break;
                }
            }
            groups.push(g)
        }
        let mut peaks = 0;
        let mut base = 0;
        let mut valleys = 0;
        let mut mixed = 0;
        let mut mixed_area = 0;
        let mut mixed_both = 0;
        let mut endpoints = 0;
        let mut chains = 0;
        let mut max_depth = 0;
        let mut up = Vec::new();
        let mut down = Vec::new();
        let mut fwd = 0;
        let mut rev = 0;
        let mut starts = vec![0; arcs.len()];
        let mut stops = starts.clone();
        let mut h = 0;
        let mut p = 0;
        for &i in &domain {
            let g = left[i];
            if g != h {
                p = 0;
                h = g
            }
            starts[i] = p;
            p += arcs[i].w;
        }
        p = 0;
        h = 0;
        for &i in &image {
            let g = right[i];
            if g != h {
                p = 0;
                h = g
            }
            stops[i] = p;
            p += arcs[i].w;
            if groups[g].a > 1 && groups[g].b > 1 {
                mixed_area += arcs[i].w
            }
        }
        for g in &groups {
            if g.a > 1 && g.b > 1 {
                mixed += 1
            }
            if g.a > 1 || g.b > 1 {
                chains += g.b
            }
        }
        // Oracle climbs repeat shared paths. The reference traverses trees once.
        for i in 0..arcs.len() {
            let mut j = i;
            if groups[left[i]].b < 2 {
                continue;
            }
            while groups[right[j]].a == 1 && groups[right[j]].b == 1 {
                j = groups[right[j]].one_out
            }
            if groups[right[j]].a == 1 {
                continue;
            }
            let x = arcs[i];
            if groups[left[i]].a > 1 && groups[right[j]].b > 1 {
                mixed_both += x.w
            }
            valleys += 1;
            let mut u = i;
            let mut off = 0;
            let mut len = 0;
            let mut depth = 0;
            loop {
                let g = right[u];
                off += stops[u];
                len += arcs[u].l;
                depth += 1;
                if groups[g].b > 1 {
                    up.push((g, off, base, x.w, len));
                    break;
                }
                u = groups[g].one_out;
            }
            fwd += depth;
            let mut v = i;
            let mut off = 0;
            let mut len = 0;
            let mut d = 0;
            loop {
                let g = left[v];
                off += starts[v];
                if groups[g].a > 1 {
                    down.push((g, off, base, x.w, len));
                    break;
                }
                v = groups[g].one_in;
                if groups[left[v]].b == 1 {
                    // Find the first split following the last merge (possibly separated
                    // by exact whole-wire matches). Rewind to the original split below.
                    let mut w = v;
                    while groups[left[w]].a == 1 && groups[left[w]].b == 1 {
                        w = groups[left[w]].one_in
                    }
                    if groups[left[w]].b == 1 {
                        down.push((g, off, base, x.w, len));
                        break;
                    }
                }
                len += arcs[v].l;
                d += 1;
            }
            max_depth = max_depth.max(depth + d);
            rev += d;
            base += x.w
        }
        up.sort_unstable();
        down.sort_unstable();
        let mut new = Vec::new();
        let mut a = 0;
        let mut b = 0;
        let mut prev = None;
        let mut over16 = 0;
        let mut area16 = 0;
        let mut material = 0;
        while a < up.len() {
            let (g, z, x, w, l) = up[a];
            let (h, y, v, t, k) = down[b];
            assert_eq!(g, h);
            if prev != Some(g) {
                peaks += 1;
                prev = Some(g)
            }
            let lo = z.max(y);
            let hi = (z + w).min(y + t);
            assert!(hi > lo);
            new.push(Arc {
                s: x + lo - z,
                t: v + lo - y,
                w: hi - lo,
                l: l + k,
            });
            if l + k > 16 {
                over16 += hi - lo;
                area16 += (hi - lo) * (l + k)
            }
            material += l + k;
            if z + w == y + t {
                endpoints += 1
            }
            a += usize::from(z + w == hi);
            b += usize::from(y + t == hi)
        }
        assert_eq!(new.len() + endpoints, 2 * valleys);
        assert_eq!(base, new.iter().map(|x| x.w).sum::<usize>());
        if open && !new.is_empty() {
            assert_eq!(mass, new.iter().map(|x| x.w * x.l).sum::<usize>())
        }
        println!("{id},{},{round},{n},{},{chains},{peaks},{mixed},{mixed_area},{mixed_both},{valleys},{base},{},{over16},{area16},{material},{max_depth},{fwd},{rev}",open as u8,arcs.len(),new.len());
        if new.is_empty() || base >= n {
            break;
        }
        arcs = new;
    }
}
