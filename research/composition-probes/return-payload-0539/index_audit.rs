// Export-only model. Explicit *orders of paths*, no live predecessor
// or inverse queries after the start. A path's names can change and
// its identity does not change. Words are concrete vectors of bytes.
#[derive(Default)]
struct Piece {
    a: u32,
    b: u32,
    w: u32,
    bytes: Vec<u8>,
}
struct Shadow {
    top: Vec<usize>,
    bottom: Vec<usize>,
    parts: Vec<Piece>,
    m: u32,
    counts: [u32; 4],
}
impl Shadow {
    fn new(v: &Arena, left: u32, m: u32) -> Self {
        let mut parts: Vec<Piece> = (0..SLOTS).map(|_| Piece::default()).collect();
        let mut a = Vec::new();
        let mut b = Vec::new();
        let [mut i, mut k] = [v[0][2] & 65535, v[0][2] >> 16];
        while i != 0 {
            let r = i as usize;
            let [name, other, prev, word] = v[r];
            assert_eq!(name, i);
            assert_eq!(other & 65535, i);
            assert_eq!(parts[r].w, 0);
            assert!(other >> 16 > 0);
            let bytes = if word == 0 {
                vec![]
            } else {
                assert_eq!(word & !255, 1 << 19);
                vec![word as u8]
            };
            parts[r] = Piece {
                a: i,
                b: i,
                w: other >> 16,
                bytes,
            };
            a.push(r);
            i = prev & 65535;
        }
        while k != 0 {
            let r = k as usize;
            assert!(b.len() < a.len());
            b.push(r);
            k = v[r][2] >> 16;
        }
        let mut u = a.clone();
        u.sort_unstable();
        let mut s = b.clone();
        s.sort_unstable();
        assert!(u == s);
        assert_eq!(u.iter().map(|&i| parts[i].w).sum::<u32>(), left + m);
        a.reverse();
        b.reverse();
        Self {
            top: a,
            bottom: b,
            parts,
            m,
            counts: [0; 4],
        }
    }
    fn exact(x: Tip, p: &Piece, t: &FlatSlice<'_>) {
        assert_eq!((x.a, x.bw & 65535, x.w()), (p.a, p.b, p.w));
        let from = (x.word & 524287) as usize;
        let mut n = (x.word >> 19) as usize;
        if n == 8191 {
            n = u32::from_le_bytes(t.v[from - 4..from].try_into().unwrap()) as usize;
        }
        assert_eq!(&t.v[from..from + n], p.bytes.as_slice());
        assert!(from + n <= t.stop);
    }
    fn tops(&self, x: Tip, y: Tip, t: &FlatSlice<'_>) {
        let i = *self.top.last().unwrap();
        let j = *self.bottom.last().unwrap();
        Self::exact(x, &self.parts[i], t);
        Self::exact(y, &self.parts[j], t);
        assert_eq!(x.prev & 65535, self.parts[self.top[self.top.len() - 2]].a);
        assert_eq!(
            y.prev >> 16,
            self.parts[self.bottom[self.bottom.len() - 2]].b
        );
        assert_eq!(x.a == y.a, i == j);
    }
    fn diagonal(&mut self, x: Tip, y: Tip) {
        assert_eq!(self.top.pop(), self.bottom.pop());
        assert_eq!(x.w(), y.w());
        self.counts[3] += 1;
    }
    fn replace(&mut self, x: Tip, y: Tip, z: Tip, t: &FlatSlice<'_>) {
        let i = self.top.pop().unwrap();
        let j = self.bottom.pop().unwrap();
        let left = self.top.iter().rposition(|&id| id == j).unwrap();
        let right = self.bottom.iter().rposition(|&id| id == i).unwrap();
        let mut p = Piece {
            a: self.parts[j].a,
            b: self.parts[i].b,
            w: x.w().min(y.w()),
            bytes: self.parts[i].bytes.clone(),
        };
        p.bytes.extend_from_slice(&self.parts[j].bytes);
        Self::exact(z, &p, t);
        if x.w() < y.w() {
            self.counts[0] += 1;
            self.parts[j].w -= x.w();
            self.parts[j].a = self.parts[i].a;
            self.top.insert(left + 1, i);
            self.bottom.push(j);
            self.parts[i] = p;
        } else if x.w() > y.w() {
            self.counts[1] += 1;
            self.parts[i].w -= y.w();
            self.parts[i].b = self.parts[j].b;
            self.bottom.insert(right + 1, j);
            self.top.push(i);
            self.parts[j] = p;
        } else {
            self.counts[2] += 1;
            self.top[left] = i;
            self.parts[i] = p;
        }
    }
    fn finish(self, v: &Arena, t: &FlatSlice<'_>, x: Tip, y: Tip, steps: usize) {
        let mut seen = vec![false; SLOTS];
        let (mut next, mut mass) = (0, 0);
        for &i in &self.top {
            let p = &self.parts[i];
            assert!(!std::mem::replace(&mut seen[p.a as usize], true));
            let r = Tip::at(v, p.a);
            Self::exact(r, p, t);
            assert_eq!(r.prev & 65535, next);
            next = p.a;
            mass += p.w;
        }
        assert_eq!(x.a, next);
        assert_eq!(mass, self.m);
        next = 0;
        for &i in &self.bottom {
            let p = &self.parts[i];
            assert!(std::mem::take(&mut seen[p.a as usize]));
            assert_eq!(v[p.b as usize][0], p.a);
            assert_eq!(v[p.a as usize][2] >> 16, next);
            next = p.b;
        }
        assert_eq!(y.bw & 65535, next);
        assert_eq!(self.top.len(), self.bottom.len());
        assert_eq!(steps, self.counts.iter().sum::<u32>() as usize);
        eprintln!(
            "paired,{},{},{},{},{},{},{}",
            self.m,
            self.top.len(),
            steps,
            self.counts[0],
            self.counts[1],
            self.counts[2],
            self.counts[3]
        );
    }
}
