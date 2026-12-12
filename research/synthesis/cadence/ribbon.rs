use super::{schedule::*, Sheet};

#[derive(Default, Clone)]
pub struct Ribbon {
    pub pool: Vec<u8>,
    pub plan: Vec<u32>,
    pub n: usize,
}
#[derive(Default)]
pub struct Bill {
    pub donor_bytes: usize,
    pub donor_uses: usize,
    pub donor_volume: usize,
    pub gaps: usize,
    pub padded: usize,
    pub donated: usize,
    pub displaced: usize,
}
impl Ribbon {
    fn command(&mut self, source: usize, val: usize) {
        assert!(source < 1 << 26 && val < 64);
        self.plan.push(((source << 6) | val) as u32);
    }
    fn tile(
        &mut self,
        src: usize,
        s: usize,
        t: usize,
        w: usize,
        b: usize,
        last: bool,
        variable: bool,
        bill: &mut Bill,
    ) {
        if s == t {
            return;
        }
        debug_assert!(last || fits(t - s, w, b));
        if variable {
            for x in (s..t).step_by(b) {
                self.command(src + x - s, b.min(t - x));
            }
        } else {
            positions(s, t, w, b, last, |j, x| {
                debug_assert!(j == self.plan.len() && x / w == j);
                let r = x - j * w;
                bill.displaced += usize::from(r != 0);
                self.command(src + x - s, r);
            });
        }
    }

    pub fn new(c: &Sheet, w: usize, b: usize, variable: bool) -> (Self, Bill) {
        assert!(w < b && b <= 64 && (!variable || b < 64));
        let h = threshold(w, b);
        let limit = h + w - 1;
        let mut q = Self {
            pool: vec![],
            plan: Vec::with_capacity(c.n.div_ceil(w)),
            n: c.n,
        };
        let mut offsets = vec![usize::MAX; c.lens.len()];
        // Reserve every eligible code before seeing any index in the tour.
        for (i, o) in offsets.iter_mut().enumerate() {
            let x = c.lookup(i);
            if x.len() >= limit {
                *o = q.pool.len();
                q.pool.extend_from_slice(x);
            }
        }
        let mut f = Bill {
            donor_bytes: q.pool.len(),
            ..Bill::default()
        };
        // end is a bank address. base is the output start of the gap.
        let (mut end, mut base) = (q.pool.len(), 0);
        for &id in &c.ids {
            let i = id as usize;
            let x = c.lookup(i);
            if offsets[i] == usize::MAX {
                q.pool.extend_from_slice(x);
                continue;
            }
            f.donor_uses += 1;
            f.donor_volume += x.len();
            let d = q.pool.len() - end;
            let p = extend(d, w, b);
            f.gaps += usize::from(d > 0);
            f.padded += usize::from(p > 0);
            f.donated += p;
            q.pool.extend_from_slice(&x[..p]);
            let split = base + d + p;
            q.tile(end, base, split, w, b, false, variable, &mut f);
            base += d + x.len();
            q.tile(
                offsets[i] + p,
                split,
                base,
                w,
                b,
                base == c.n,
                variable,
                &mut f,
            );
            end = q.pool.len();
        }
        assert_eq!(base + q.pool.len() - end, c.n);
        q.tile(end, base, c.n, w, b, true, variable, &mut f);
        if !variable {
            assert_eq!(q.plan.len(), c.n.div_ceil(w));
        }
        q.pool.resize(q.pool.len() + b, 0);
        (q, f)
    }
    pub fn render<const W: usize, const B: usize>(&self, out: &mut Vec<u8>, base: usize) {
        out.resize(base + self.n + B, 0);
        let mut pos = base;
        for &entry in &self.plan {
            let p = (entry >> 6) as usize;
            let j = (entry & 63) as usize;
            let start = if W == 0 { pos } else { pos + j };
            out[start..start + B].copy_from_slice(&self.pool[p..p + B]);
            pos += if W == 0 { j } else { W };
        }
        if W == 0 {
            assert_eq!(pos, base + self.n);
        }
        out.truncate(base + self.n);
    }
}
