use super::{four, Program, Scratch, Write};
#[derive(Clone)]
pub struct Layout {
    pub p: Program,
    queue: Vec<u64>,
}
impl Layout {
    pub fn new(a: &Program, tapes: bool, sources: bool) -> Self {
        let mut queue = vec![];
        let mut p = Program {
            n: a.n,
            root: a.root,
            split: a.split,
            pool: a.pool.clone(),
            ops: a.ops.clone(),
            slots: a.slots.clone(),
            alarms: a.alarms.clone(),
            start: a.start.clone(),
            ..Program::default()
        };
        if a.ring() {
            return Layout { p, queue };
        }
        a.order(&mut queue);
        let mut word = vec![u32::MAX; a.start.len() - 1];
        let mut addr = vec![u32::MAX; a.units.len()];
        let mut pool = vec![];
        let mut at = 0u32;
        let mut new_to_old = Vec::new();
        let mut active = Vec::new();
        for &x in &queue {
            let i = (x >> 16) as u16 as usize;
            if word[i] != u32::MAX {
                continue;
            }
            word[i] = new_to_old.len() as u32;
            new_to_old.push(i);
            let (lo, hi) = (a.start[i] as usize, a.start[i + 1] as usize);
            if sources {
                for &u in &a.index[lo..hi] {
                    let id = u as usize;
                    let op = a.units[id];
                    let (q, n) = ((op >> 6) as usize, (op & 63) as usize);
                    if addr[id] == u32::MAX {
                        addr[id] = ((pool.len() as u32) << 6) + (op & 63);
                        pool.extend_from_slice(&a.pool[q..q + n]);
                    }
                }
            }
            at += (hi - lo) as u32;
        }
        assert_eq!(at as usize, a.ops.len());
        if sources {
            pool.resize(pool.len() + 32, 0);
            assert_eq!(pool.len(), a.pool.len());
            p.pool = pool;
            for (x, &i) in p.ops.iter_mut().zip(&a.index) {
                assert_ne!(addr[i as usize], u32::MAX);
                *x = addr[i as usize];
            }
        }
        if tapes {
            // Renumber labels to allow adjacent (begin,end) indexing.
            // The stored program order helps the memory system. The
            // exact occurrence order is still required for traversal.
            p.start.clear();
            for &id in &new_to_old {
                p.start.push(active.len() as u32);
                active.extend_from_slice(&p.ops[a.start[id] as usize..a.start[id + 1] as usize]);
            }
            p.start.push(active.len() as u32);
            assert_eq!(active.len(), a.ops.len());
            p.ops = active;
            let shift = |i: usize, site: u32| {
                assert!(a.start[i] << 5 <= site && site < a.start[i + 1] << 5);
                ((p.start[word[i] as usize]) << 5) + (site - (a.start[i] << 5))
            };
            p.split = shift((queue[0] >> 16) as u16 as usize, p.split);
            for x in &mut p.slots {
                let i = (*x >> 16) as u16 as usize;
                for q in &mut p.alarms[(*x >> 32) as u16 as usize..(*x >> 48) as usize] {
                    *q = shift(i, *q);
                }
                *x = (*x & !(0xffff << 16)) | ((word[i] as u64) << 16);
            }
            p.order(&mut queue);
        }
        Layout { p, queue }
    }
    #[inline(never)]
    pub fn run(&self, tmp: &mut Scratch, out: &mut Vec<u8>, base: usize, supplied: bool) -> bool {
        let p = &self.p;
        let order = if supplied {
            &self.queue
        } else {
            p.order(&mut tmp.order);
            &tmp.order
        };
        let limit = base + p.n + 32;
        out.resize(limit, 0);
        let mut w = Write {
            out,
            d: base,
            reset: base,
            limit,
        };
        p.through::<true>(order, |lo, hi, alarms| {
            p.part::<false>(lo, hi, alarms, &mut w)
        });
        assert_eq!(w.d + 32, w.limit);
        w.out.truncate(w.d);
        !four(w.out, w.d, w.reset)
    }
}
