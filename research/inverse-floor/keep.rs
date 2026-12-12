//! Exactly D's commands and count source. Keep initialized logical length separate.
use crate::{cursor::Cursor, tape::Tape};
#[inline]
fn send(ops: &[u32], pool: &[u8], out: &mut [u8], mut pos: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        out[pos..pos + 32].copy_from_slice(&pool[p..p + 32]);
        pos += (op & 63) as usize;
    }
    pos
}
pub fn retained(t: &Tape, c: &Cursor, out: &mut Vec<u8>, base: usize) -> usize {
    let mut need = base + t.n + 32;
    if out.len() < need {
        out.resize(need, 0)
    }
    let mut i = base;
    let mut start = 0;
    for &(stop, x) in &c.stops {
        let stop = stop as usize;
        i = send(&t.ops[start..stop], &t.pool, out, i);
        let v = out[i - 1];
        let n = t.pool[x as usize] as usize;
        need = need - 1 + n;
        if out.len() < need {
            out.resize(need, 0)
        }
        out[i..i + n].fill(v);
        i += n;
        start = stop;
    }
    i = send(&t.ops[start..], &t.pool, out, i);
    assert_eq!(i + 32, need);
    i
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regrow() {
        let mut out = vec![];
        let mut other = vec![255; 1];
        let mut begin = 1;
        for j in 0..=255u8 {
            if j % 5 == 0 {
                other.truncate(1);
                begin = 1
            }
            let a = j ^ 18;
            let mut t = Tape {
                n: 12,
                pool: vec![1, a, a, a, a, j, a, a, a, a, 0, 32],
                ops: vec![12],
                ..Tape::default()
            };
            t.pool.resize(12 + 32, 0);
            let c = Cursor::attach(&mut t, &[5, 10]);
            if out.is_empty() {
                out.push(255)
            }
            c.direct_into(&t, &mut other, begin);
            let stop = retained(&t, &c, &mut out, begin);
            assert_eq!(&out[..stop], other);
            begin = stop;
        }
    }
}
