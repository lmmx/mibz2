//! Offline oracle for the cost of recovering D_T from H_B. The dense
//! arrays and the precomputed direct rays are exclusively for checking.
use super::Product;
#[derive(Clone, Copy, Default)]
struct Step {
    y: u32,
    end: u32,
    width: u32,
}
#[derive(Clone, Copy, Default)]
struct Path {
    x: u32,
    cap: u32,
    y: u32,
    margin: u32,
    w: u32,
    len: u32,
}
#[derive(Default)]
struct Shape {
    t: u32,
    rays: Vec<Path>,
    mark: Path,
    m: u32,
    k: usize,
    h: u32,
    active: usize,
    long: u32,
    area: u32,
}
#[derive(Clone, Copy, Default)]
struct Coarse {
    delta: u32,
    len: u32,
    safe: u32,
    stop: u32,
    id: u32,
}
#[derive(Default)]
pub struct Oracle {
    runs: Vec<(u32, u32, u32)>,
    raw: Vec<Step>,
    shapes: Vec<Shape>,
    coarse: Vec<Coarse>,
    used: Vec<bool>,
}
impl Oracle {
    pub fn header() {
        println!("id,b,t,n,r,kb,kt,m,coarse,hb,wb,saved,words,cover,rays,active,h,seed,long,area,steps,jumps,bytes,distinct,distinct_bytes,extra,largest")
    }
    pub fn base(&mut self, r: &[u16], n: u32, p: u32) {
        let mut offset = [0u32; 257];
        for &t in r {
            offset[(t >> 8) as usize + 1] += (t & 255) as u32
        }
        for i in 1..=256 {
            offset[i] += offset[i - 1]
        }
        self.raw.resize(n as usize, Step::default());
        self.runs.clear();
        let (mut i, mut s) = (0, 0u32);
        while i < r.len() {
            let a = r[i];
            i += 1;
            let mut w = (a & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == a >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1;
                }
            }
            let v = &mut offset[(a >> 8) as usize];
            self.runs.push((s, *v, w));
            for j in 0..w {
                self.raw[(*v + j) as usize] = Step {
                    y: s + j,
                    end: *v + w,
                    width: w,
                }
            }
            s += w;
            *v += w;
        }
        assert_eq!(s, n);
        self.shapes.clear();
        let mut exist = vec![0u32; n as usize];
        for t in [2, 4, 8, 16, 32, 64] {
            let mut data = Shape {
                t,
                ..Default::default()
            };
            let mut right = n;
            for i in (0..n).rev() {
                if self.raw[i as usize].width >= t {
                    right = i
                }
                exist[i as usize] = right;
            }
            let trace = |x: u32, cap: u32| {
                let (mut y, mut w, mut len) = (x, cap, 0u32);
                while self.raw[y as usize].width >= t {
                    let z = self.raw[y as usize];
                    w = w.min(z.end - y);
                    y = z.y;
                    len += 1;
                    assert!(len <= n)
                }
                let margin = exist[y as usize] - y;
                Path {
                    x,
                    cap,
                    y,
                    margin,
                    w: w.min(margin),
                    len,
                }
            };
            let mut q = 0;
            let mut mass = 0;
            for &(s, _, w) in self.runs.iter().chain(std::iter::once(&(n, 0, n))) {
                if w < t {
                    continue;
                }
                if s < n {
                    data.k += 1
                }
                while q < s {
                    let z = trace(q, s - q);
                    q += z.w;
                    data.m += z.w;
                    data.active += usize::from(z.len != 0);
                    data.h += z.len;
                    mass += z.w * z.len;
                    if z.len >= 16 {
                        data.long += z.w;
                        data.area += z.w * (z.len + 1)
                    }
                    data.rays.push(z);
                }
                q = s + w;
            }
            assert_eq!(mass + data.m, n);
            data.mark = trace(p, 1);
            let seed = data.mark.len;
            if seed > 0 {
                let y = data.mark.y;
                let z = data
                    .rays
                    .iter()
                    .find(|z| z.y <= y && y < z.y + z.w)
                    .unwrap();
                let before = z.len + 1;
                let after = before - seed;
                if before > 16 {
                    data.long -= 1;
                    data.area -= before
                }
                for len in [seed, after] {
                    if len > 16 {
                        data.long += 1;
                        data.area += len
                    }
                }
            }
            self.shapes.push(data)
        }
    }
    pub fn compare<const B: u32>(&mut self, prod: &Product<B>, id: usize) {
        let n = self.raw.len();
        let phi = B - 1;
        self.coarse.clear();
        self.coarse.resize(n, Coarse::default());
        let mut needed = 0u32;
        let mut words = 0;
        for (i, z) in prod.choices.iter().enumerate() {
            let a = z.lo.max(phi) - phi;
            let stop = z.hi - phi;
            let mut x = a;
            let mut right = n as u32;
            for _ in 0..z.len {
                let k = self.raw[x as usize];
                assert!(k.width >= B);
                right = right.min(k.end - x);
                x = k.y;
            }
            assert_eq!(x, a.wrapping_add(z.delta));
            assert!(right >= stop - a);
            if z.len > 0 {
                words += 1;
                needed += z.len
            }
            self.coarse[a as usize..stop as usize].fill(Coarse {
                delta: z.delta,
                len: z.len,
                safe: right + a,
                stop,
                id: i as u32,
            });
        }
        let [coarse, _, hb, coverage, _, seed] = prod.counts();
        let start = prod.mark - phi;
        if self.coarse[start as usize].stop == 0 {
            self.coarse[start as usize] = Coarse {
                delta: prod.initial.delta,
                len: prod.initial.len,
                safe: start + 1,
                stop: start + 1,
                id: prod.choices.len() as u32,
            };
        }
        self.used.resize(prod.choices.len() + 1, false);
        for z in &self.shapes {
            if z.t > B {
                continue;
            }
            self.used.fill(false);
            let (
                mut steps,
                mut jumps,
                mut bytes,
                mut distinct,
                mut material,
                mut extra,
                mut largest,
            ) = (0, 0, 0, 0, 0, 0, 0);
            for ray in z.rays.iter().chain(std::iter::once(&z.mark)) {
                let (mut x, mut w, mut len) = (ray.x, ray.cap, 0u32);
                let mut restrict = w;
                let mut ops = 0;
                loop {
                    let k = self.coarse[x as usize];
                    assert!(k.stop > x);
                    restrict = restrict.min(k.stop - x);
                    if k.len > 0 {
                        if !self.used[k.id as usize] {
                            distinct += 1;
                            material += k.len;
                            self.used[k.id as usize] = true;
                        }
                        jumps += 1;
                        bytes += k.len;
                        w = w.min(k.safe - x);
                        x = x.wrapping_add(k.delta);
                        len += k.len;
                    }
                    ops += 1;
                    let f = self.raw[x as usize];
                    if f.width < z.t {
                        break;
                    }
                    w = w.min(f.end - x);
                    x = f.y;
                    len += 1;
                    steps += 1;
                }
                assert_eq!((x, w.min(ray.margin), len), (ray.y, ray.w, ray.len));
                extra += u32::from(restrict < ray.w);
                largest = largest.max(ops);
            }
            assert_eq!(steps + bytes, z.h + z.mark.len);
            let v = [
                id,
                B as usize,
                z.t as usize,
                n,
                self.runs.len(),
                prod.cols.len(),
                z.k,
                z.m as usize,
                coarse,
                hb,
                seed,
                needed as usize,
                words,
                coverage,
                z.rays.len(),
                z.active,
                z.h as usize,
                z.mark.len as usize,
                z.long as usize,
                z.area as usize,
                steps as usize,
                jumps as usize,
                bytes as usize,
                distinct,
                material as usize,
                extra as usize,
                largest,
            ];
            println!(
                "{}",
                v.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
    }
}
