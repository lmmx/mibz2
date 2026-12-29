// Compact serial boundary. q is an oracle expansion of the ranked queues.
// It is never counted as a free input for paid wiring.
pub struct Block {
    pub n: u32,
    pub m: u32,
    pub root: u32,
    pub bits: u32,
    pub thin: [u32; 256],
    pub rows: [u32; 256],
    pub strips: Vec<[u32; 3]>,
    pub q: Vec<u32>,
    pub bands: Vec<[u32; 3]>,
    pub edges: Vec<u32>,
    pub words: Vec<Vec<u8>>,
}
fn read(p: &mut &[u8]) -> u32 {
    let (a, b) = p.split_at(4);
    *p = b;
    u32::from_le_bytes(a.try_into().unwrap())
}
pub fn load() -> Vec<Block> {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut p = &data[..];
    let mut blocks = vec![];
    while !p.is_empty() {
        let [n, m, root, s, b, bits, h] = std::array::from_fn(|_| read(&mut p));
        let thin = std::array::from_fn(|_| read(&mut p));
        let rows = std::array::from_fn(|_| read(&mut p));
        let strips = (0..s)
            .map(|_| std::array::from_fn(|_| read(&mut p)))
            .collect();
        let q = (0..m).map(|_| read(&mut p)).collect();
        let bands = (0..b)
            .map(|_| std::array::from_fn(|_| read(&mut p)))
            .collect();
        let edges = (0..m).map(|_| read(&mut p)).collect();
        let words = (0..h)
            .map(|_| {
                let l = read(&mut p) as usize;
                let (a, b) = p.split_at(l);
                p = b;
                a.to_vec()
            })
            .collect();
        let x = Block {
            n,
            m,
            root,
            bits,
            thin,
            rows,
            strips,
            q,
            bands,
            edges,
            words,
        };
        x.check();
        blocks.push(x)
    }
    blocks
}
impl Block {
    pub fn check(&self) {
        assert_eq!(self.rows.iter().sum::<u32>(), self.n);
        let mut src = 0;
        let mut mass = 0;
        for &[end, dst, c] in &self.bands {
            for j in 0..end - src {
                assert_eq!(
                    self.edges[(dst + j) as usize],
                    self.q[(src + j) as usize] | c << self.bits
                );
                mass += self.words[c as usize].len();
            }
            src = end;
        }
        assert_eq!(mass, self.n as usize);
        assert_eq!(src, self.m);
        let mut seen = vec![false; self.m as usize];
        let mut x = self.root;
        for _ in 0..self.m {
            assert!(!std::mem::replace(&mut seen[x as usize], true));
            x = self.edges[x as usize] & ((1 << self.bits) - 1);
        }
        assert_eq!(x, self.root);
    }
}
