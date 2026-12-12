use crate::atlas::Atlas;
use crate::survivors::Edits;
use mibz2::Kernels;
const NO: u32 = u32::MAX;
const ID: u32 = 1 << 31;
#[derive(Clone)]
pub struct Tape {
    pub ops: Vec<u32>,
    pub starts: Vec<u32>,
}
impl Tape {
    pub fn new<const PAGE: usize, const W: usize>(a: &Atlas) -> Self {
        assert!(W < 64 && PAGE >= W && a.pool.len() <= 1 << 20);
        let mut starts = vec![NO; a.pool.len().div_ceil(PAGE)];
        let mut ops = vec![];
        let mut id = vec![];
        let mut i = 0;
        while i < a.pos.len() {
            let pos = a.pos[i];
            let p = (pos & !ID) as usize;
            let start = i;
            i += 1;
            while i < a.pos.len() && i - start < W && (a.pos[i] & !ID) as usize == p + i - start {
                i += 1;
            }
            let n = i - start;
            if pos & ID != 0 {
                for x in p / PAGE..=(p + n - 1) / PAGE {
                    if starts[x] == NO {
                        starts[x] = ops.len() as u32;
                    }
                }
            }
            id.push(pos & ID != 0);
            ops.push(((p as u32) << 12) | n as u32);
        }
        let mut next = ops.len();
        for i in (0..ops.len()).rev() {
            ops[i] |= (((next - i).min(63)) as u32) << 6;
            if id[i] {
                next = i;
            }
        }
        Self { ops, starts }
    }
    pub fn size(&self) -> usize {
        4 * (self.ops.len() + self.starts.len())
    }
    pub fn locate<const PAGE: usize, const JUMP: bool>(
        &self,
        at: usize,
        steps: &mut usize,
    ) -> (usize, usize) {
        let mut i = self.starts[at / PAGE] as usize;
        loop {
            let z = self.ops[i];
            let from = (z >> 12) as usize;
            *steps += 1;
            if at.wrapping_sub(from) < (z & 63) as usize {
                return (i, at - from);
            }
            i += if JUMP { ((z >> 6) & 63) as usize } else { 1 };
        }
    }
    pub fn clocks<const PAGE: usize, const JUMP: bool>(
        &self,
        seed: &[u8],
        k: Kernels,
        e: &mut Edits,
    ) {
        mibz2::scan_counts(seed, &mut e.runs, k).unwrap();
        e.map.clear();
        e.inspections = 0;
        let mut last = (0usize, 0usize);
        for &(at, _, _) in &e.runs {
            let m = self.locate::<PAGE, JUMP>(at as usize + 4, &mut e.inspections);
            assert!(e.map.is_empty() || m > last);
            e.map.push(m);
            last = m;
        }
    }
}
