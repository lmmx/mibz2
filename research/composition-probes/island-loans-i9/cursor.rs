use crate::tape::Tape;
#[derive(Clone, Default)]
pub struct Cursor {
    // (stop before op, offset of count byte)
    pub stops: Vec<(u32, u32)>,
}
impl Cursor {
    pub fn classify(x: &[u8]) -> Vec<usize> {
        let mut i = 0;
        let mut result = vec![];
        while i + 3 < x.len() {
            let a = x[i];
            if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
                i += 4;
                assert!(i < x.len());
                result.push(i);
            }
            i += 1;
        }
        result
    }
    pub fn attach(t: &mut Tape, cuts: &[usize]) -> Self {
        assert!(!t.ops.is_empty());
        let mut stops = vec![];
        if !cuts.is_empty() {
            let mut new = Vec::with_capacity(t.ops.len() + cuts.len());
            let mut i = 0;
            for &op in &t.ops {
                let mut p = op >> 6;
                let end = i + (op & 63) as usize;
                while stops.len() < cuts.len() && cuts[stops.len()] < end {
                    let len = (cuts[stops.len()] - i) as u32;
                    if len > 0 {
                        new.push((p << 6) | len);
                    }
                    p += len;
                    stops.push((new.len() as u32, p));
                    i += len as usize + 1;
                    p += 1;
                }
                if i < end {
                    new.push((p << 6) | ((end - i) as u32));
                }
                i = end;
            }
            assert_eq!(i, t.n);
            assert_eq!(stops.len(), cuts.len());
            t.ops = new;
        }
        Self { stops }
    }
    pub fn direct(&self, t: &Tape, out: &mut Vec<u8>) {
        self.direct_into(t, out, 0)
    }
    pub fn direct_into(&self, t: &Tape, out: &mut Vec<u8>, base: usize) {
        // Keep a 32-byte red zone. Every next command overwrites all
        // excess bytes that can belong to the final answer.
        out.resize(base + t.n + 32, 0);
        let mut i = base;
        let mut start = 0;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst(&t.ops[start..stop], &t.pool, out, i);
            let byte = out[i - 1];
            let n = t.pool[offset as usize] as usize;
            growth += n as isize - 1;
            let need = base + (t.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + n].fill(byte);
            i += n;
            start = stop;
        }
        i = burst(&t.ops[start..], &t.pool, out, i);
        out.truncate(i);
    }
}
#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}
