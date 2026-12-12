// One physical access path for all four combinations of grants.
#[derive(Clone, Copy, Debug)]
struct Range {
    a: u32,
    b: u32,
    x: u32,
    y: u32,
}
impl Range {
    fn issue(&self, t: &Tape, c: &Cursor, visit: &mut impl FnMut(u32, u32)) {
        let mut start = self.a as usize;
        let mut burst = |stop: usize, include: Option<u32>| {
            for &op in &t.ops[start..stop] {
                visit(op >> 6, op & 63)
            }
            if let Some(at) = include {
                visit(at, 1)
            }
            start = stop;
        };
        for &(where_, at) in &c.stops[self.x as usize..self.y as usize] {
            burst(where_ as usize, Some(at));
        }
        burst(self.b as usize, None);
    }
}
#[derive(Clone)]
struct Plan {
    t: Tape,
    c: Cursor,
    path: Vec<Range>,
}
impl Plan {
    fn from(s: &Open) -> Self {
        let mut index = s.pivot;
        let mut path = Vec::with_capacity(s.ends.len() - 1);
        loop {
            let (a, x) = s.ends[index];
            let (b, y) = s.ends[index + 1];
            path.push(Range {
                a,
                b,
                x: x >> 10,
                y: y >> 10,
            });
            assert!(path.len() < s.ends.len());
            if y & 1023 == 0 {
                break;
            }
            let q = ((y & 1023) - 1) as usize;
            let j = q ^ s.get::<3>(q >> 1) as usize;
            index = j + usize::from(j >= s.pivot);
        }
        assert_eq!(path.len() + 1, s.ends.len());
        Self {
            t: s.t.clone(),
            c: s.c.clone(),
            path,
        }
    }
    fn order(&self) -> Self {
        let mut p = self.clone();
        p.t.ops.clear();
        p.c.stops.clear();
        for r in &mut p.path {
            let a = p.t.ops.len() as u32;
            let x = p.c.stops.len() as u32;
            p.t.ops
                .extend_from_slice(&self.t.ops[r.a as usize..r.b as usize]);
            for &(op, pos) in &self.c.stops[r.x as usize..r.y as usize] {
                assert!(op >= r.a && op <= r.b);
                p.c.stops.push((a + (op - r.a), pos));
            }
            *r = Range {
                a,
                x,
                b: p.t.ops.len() as u32,
                y: p.c.stops.len() as u32,
            };
        }
        assert_eq!(self.t.ops.len(), p.t.ops.len());
        assert_eq!(self.c.stops.len(), p.c.stops.len());
        p
    }
    fn place(&self) -> Self {
        let mut p = self.clone();
        p.t.pool.clear();
        let n = self.t.pool.len() - 32;
        let mut to = vec![u32::MAX; n];
        let mut inverse = vec![];
        for r in &self.path {
            r.issue(&self.t, &self.c, &mut |start, len| {
                for i in start..start + len {
                    if to[i as usize] == u32::MAX {
                        to[i as usize] = p.t.pool.len() as u32;
                        inverse.push(i);
                        p.t.pool.push(self.t.pool[i as usize]);
                    }
                }
            });
        }
        assert_eq!(p.t.pool.len(), n);
        p.t.pool.resize(n + 32, 0);
        for op in &mut p.t.ops {
            let i = *op >> 6;
            let len = *op & 63;
            let at = to[i as usize];
            for j in 0..len {
                assert_eq!(inverse[(at + j) as usize], i + j)
            }
            *op = (at << 6) | len;
        }
        for (_, a) in &mut p.c.stops {
            let i = to[*a as usize];
            assert_eq!(inverse[i as usize], *a);
            *a = i;
        }
        p
    }
    fn four(s: &Open, t: &Tape) -> [Self; 4] {
        let a = Self::from(s);
        let b = a.place();
        let c = a.order();
        let d = c.place();
        assert_eq!(b.t.pool, t.pool);
        assert_eq!(d.t.pool, t.pool);
        let v = b.order();
        assert_eq!(v.t.ops, d.t.ops);
        assert_eq!(v.c.stops, d.c.stops);
        [a, b, c, d]
    }
    #[inline(never)]
    fn run(&self, buf: &mut Vec<u8>, from: usize) -> usize {
        let mut need = from + self.t.n + 32;
        if buf.len() < need {
            buf.resize(need, 0)
        }
        let mut x = from;
        for r in &self.path {
            let mut i = r.a as usize;
            for &(op, at) in &self.c.stops[r.x as usize..r.y as usize] {
                x = send(&self.t.ops[i..op as usize], &self.t.pool, buf, x);
                let v = buf[x - 1];
                let count = self.t.pool[at as usize] as usize;
                need = need - 1 + count;
                if buf.len() < need {
                    buf.resize(need, 0)
                }
                buf[x..x + count].fill(v);
                x += count;
                i = op as usize;
            }
            x = send(&self.t.ops[i..r.b as usize], &self.t.pool, buf, x);
        }
        assert_eq!(x + 32, need);
        x
    }
}
