use std::io::Read;
pub struct Graph {
    pub crc: u32,
    pub n: usize,
    pub root: usize,
    pub hub: Vec<[u32; 4]>,
    pub term: Vec<[u32; 4]>,
}
impl Graph {
    pub fn read(r: &mut impl Read) -> Self {
        fn word(f: &mut impl Read) -> u32 {
            let mut b = [0; 4];
            f.read_exact(&mut b).unwrap();
            u32::from_le_bytes(b)
        }
        let crc = word(r);
        let n = word(r) as usize;
        let root = word(r) as usize;
        let h = word(r) as usize;
        let t = word(r) as usize;
        let mut set = |c| (0..c).map(|_| std::array::from_fn(|_| word(r))).collect();
        Self {
            crc,
            n,
            root,
            hub: set(h),
            term: set(t),
        }
    }
    pub fn counts(&self) -> (Vec<u32>, Vec<u32>) {
        let mut starts = vec![0; self.term.len()];
        for &[a, b, c, _] in &self.hub {
            for i in [a, b, c] {
                starts[i as usize] += 1;
            }
        }
        let mut total = starts.clone();
        for i in (1..total.len()).rev() {
            let [a, b, n, _] = self.term[i];
            assert!(
                a < i as u32
                    && b < i as u32
                    && n == 1 + self.term[a as usize][2] + self.term[b as usize][2]
            );
            let v = total[i];
            total[a as usize] += v;
            total[b as usize] += v;
        }
        assert_eq!(total[1..].iter().sum::<u32>() as usize, self.n);
        (starts, total)
    }
    pub fn trace(&self, mut visit: impl FnMut(usize, usize)) {
        let mut at = 0;
        let mut h = self.root;
        let mut todo = vec![];
        for j in 0..self.hub.len() {
            assert!(h != self.root || j == 0);
            let [a, b, c, t] = self.hub[h];
            for id in [a, b, c] {
                todo.push(id);
                while let Some(u) = todo.pop() {
                    if u == 0 {
                        continue;
                    }
                    if u >= (1 << 31) {
                        at += 1;
                        continue;
                    }
                    visit(u as usize, at);
                    let [x, y, _, _] = self.term[u as usize];
                    todo.extend([y, u | (1 << 31), x]);
                }
            }
            h = t as usize;
        }
        assert_eq!(h, self.root);
        assert_eq!(at, self.n);
    }
    pub fn audit(&self, lap: &[u8]) -> (Vec<usize>, Vec<usize>) {
        let mut offsets = vec![usize::MAX; self.term.len()];
        self.trace(|i, p| {
            let [x, _, _, c] = self.term[i];
            assert_eq!(lap[p + self.term[x as usize][2] as usize] as u32, c);
            offsets[i] = p;
        });
        let mut ends = vec![0];
        let mut pos = 0;
        let mut h = self.root;
        for _ in 0..self.hub.len() {
            let [a, b, c, t] = self.hub[h];
            if pos > 0 {
                assert!(lap[pos - 1] < lap[pos]);
            }
            for id in [a, b, c] {
                pos += self.term[id as usize][2] as usize;
            }
            ends.push(pos);
            h = t as usize;
        }
        assert_eq!(pos, lap.len());
        (offsets, ends)
    }
}
