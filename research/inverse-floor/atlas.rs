// The full forward source independently of a request's previous placement.
// Comparisons with residual mass and height are cold controls.
use crate::chronicle::Scheme;
use crate::survivors::{Burst, Data, PAGE};
pub const NONE: u32 = u32::MAX;
const ID: u32 = 1 << 31;
pub struct Flow {
    pub parent: Vec<u32>,
    pub mass: Vec<u8>,
    pub depth: Vec<u8>,
    pub decreased: usize,
}
impl Flow {
    pub fn new(s: &Scheme, book: &[u8]) -> Self {
        assert!(!s.forward && s.raw == book.len());
        let n = book.len();
        let mut parent = vec![NONE; n];
        let mut mass = vec![1u8; n];
        let mut depth = vec![0u8; n];
        let mut at = 0;
        for p in &s.pairs {
            at += p.raw_gap;
            if p.n != 0 {
                assert!(at + p.n <= p.src && p.src + p.n <= n);
                for j in 0..p.n {
                    let x = at + j;
                    let y = p.src + j;
                    parent[x] = y as u32;
                    mass[y] = mass[y].saturating_add(mass[x]);
                    depth[y] = depth[y].max(depth[x] + 1);
                }
            }
            at += p.n;
        }
        assert_eq!(at, n);
        let mut decreased = 0;
        for (&m, &x) in mass.iter().zip(book) {
            assert!(m <= x);
            decreased += usize::from(m < x);
        }
        Self {
            parent,
            mass,
            depth,
            decreased,
        }
    }
}
pub struct Atlas {
    pub pool: Vec<u8>,
    pub pos: Vec<u32>,
    pub pads: usize,
}
impl Atlas {
    pub fn from(x: &[u8], f: &Flow, marks: &[u8], gate: u8) -> Self {
        let mut pos = vec![NONE; x.len()];
        let mut pool = vec![];
        let mut gap = false;
        let mut pads = 0;
        assert_eq!(x.len(), marks.len());
        for (i, ((&p, &m), &a)) in f.parent.iter().zip(marks).zip(x).enumerate() {
            if p == NONE || m >= gate {
                if gap && pool.last().is_some_and(|&b| b == a) {
                    pool.push(a ^ 1);
                    pads += 1;
                }
                gap = false;
                pos[i] = pool.len() as u32 | ID;
                pool.push(a);
            } else {
                gap = true;
            }
        }
        for i in (0..pos.len()).rev() {
            if pos[i] == NONE {
                pos[i] = pos[f.parent[i] as usize] & !ID;
            }
        }
        Self { pool, pos, pads }
    }
    pub fn words(&self, w: usize) -> Burst {
        let mut page = vec![NONE; self.pool.len().div_ceil(PAGE)];
        let mut ops = Vec::with_capacity(self.pos.len().div_ceil(w));
        let mut i = 0;
        while i < self.pos.len() {
            let id = self.pos[i];
            let src = (id & !ID) as usize;
            let start = i;
            i += 1;
            while i < self.pos.len()
                && i - start < w
                && (self.pos[i] & !ID) as usize == src + (i - start)
            {
                // A prior alias can only go to an equal or later surviving position.
                assert!(self.pos[i - 1] & ID != 0 || self.pos[i] & ID == 0);
                i += 1;
            }
            let n = i - start;
            if id & ID != 0 {
                let a = src / PAGE;
                let b = (src + n - 1) / PAGE;
                if page[a] == NONE {
                    page[a] = ops.len() as u32;
                }
                if page[b] == NONE {
                    page[b] = ops.len() as u32;
                }
            }
            assert!(src < 1 << 24 && n < 256);
            ops.push(((src as u32) << 8) | n as u32);
        }
        Burst { page, ops }
    }
    pub fn packed(mut self, guard: usize) -> Data {
        self.pool.resize(self.pool.len() + guard, 0);
        Data {
            seed: self.pool,
            n: self.pos.len(),
        }
    }
}
pub fn next_width<'a>(book: &mut &'a [u8], n: usize) -> &'a [u8] {
    assert_eq!(
        u32::from_le_bytes(book[..4].try_into().unwrap()) as usize,
        n
    );
    let (a, b) = book[4..].split_at(n);
    *book = b;
    a
}
