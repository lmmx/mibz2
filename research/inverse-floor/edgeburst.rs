// True raw extent = low six bits. The guard authorises the fixed-width
// overcopy of each uninterrupted instruction. Partial commands are exact.
use crate::leap::Tape;
use crate::survivors::{Data, Edits};
use mibz2::Kernels;

#[derive(Clone)]
pub struct Program {
    pub tape: Tape,
    pub src: Data,
}
#[inline]
fn whole(mut at: usize, out: &mut [u8], ops: &[u32], s: &[u8]) -> usize {
    for &op in ops {
        let x = (op >> 12) as usize;
        out[at..at + 32].copy_from_slice(&s[x..x + 32]);
        at += (op & 63) as usize;
    }
    at
}
#[inline]
fn tail(at: usize, out: &mut [u8], w: u32, start: usize, s: &[u8]) -> usize {
    let len = (w & 63) as usize;
    let x = (w >> 12) as usize;
    let b = at + (len - start);
    out[at..b].copy_from_slice(&s[x + start..x + len]);
    b
}
impl Program {
    pub fn edits<const JUMP: bool>(&self, k: Kernels, e: &mut Edits) {
        let s = &self.src.seed;
        self.tape.clocks::<256, JUMP>(&s[..s.len() - 32], k, e);
    }
    pub fn play(&self, out: &mut Vec<u8>, base: usize, cuts: &[(usize, usize)]) -> usize {
        let s = &self.src.seed;
        let ops = &self.tape.ops;
        let mut need = base + self.src.n + 32;
        if out.len() < need {
            out.resize(need, 0);
        }
        let mut at = base;
        let (mut i, mut used) = (0usize, 0usize);
        for &(stop, byte) in cuts {
            if i < stop {
                if used != 0 {
                    at = tail(at, out, ops[i], used, s);
                    i += 1;
                }
                at = whole(at, out, &ops[i..stop], s);
                used = 0;
            }
            let x = (ops[stop] >> 12) as usize;
            let before = byte - used;
            out[at..at + before].copy_from_slice(&s[x + used..x + byte]);
            at += before;
            let a = out[at - 1];
            let n = s[x + byte] as usize;
            need = need - 1 + n;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[at..at + n].fill(a);
            at += n;
            i = stop;
            used = byte + 1;
        }
        if used > 0 {
            at = tail(at, out, ops[i], used, s);
            i += 1;
        }
        at = whole(at, out, &ops[i..], s);
        assert_eq!(need, at + 32);
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::{Atlas, Flow};
    use crate::chronicle::{Move, Protect, Scheme};
    #[test]
    fn every_byte() {
        let mut e = Edits::default();
        let mut out = vec![29; 11];
        let k = Kernels::detect();
        for n in [
            1, 11, 13, 26, 27, 28, 54, 61, 62, 123, 245, 249, 255, 256, 515,
        ] {
            for b in 0..=255u8 {
                let mut f: Vec<_> = (0..n).map(|x| x as u8).collect();
                f.extend_from_slice(&[1, 1, 1, 1, b, 1, 1, 1, 1, 0, 3, 3, 3, 3, b, 2]);
                let w = f.len();
                let raw = f.repeat(11);
                let mut check = vec![];
                mibz2::rle::unrle(&raw, &mut check, k).unwrap();
                let moves = [
                    Move {
                        dst: 0,
                        src: w * 6,
                        n: w * 5,
                    },
                    Move {
                        dst: w * 5,
                        src: w * 9,
                        n: w * 2,
                    },
                    Move {
                        dst: w * 9,
                        src: w * 10,
                        n: w,
                    },
                ];
                let protect = Protect::build(&raw);
                let s = Scheme::compile(&raw, &moves, &protect, 1, false);
                let marks = vec![255; raw.len()];
                let flow = Flow::new(&s, &marks);
                let z = Atlas::from(&raw, &flow, &flow.mass, 3);
                let p = Program {
                    tape: Tape::new::<256, 32>(&z),
                    src: z.packed(32),
                };
                p.edits::<false>(k, &mut e);
                let normal = e.map.clone();
                p.edits::<true>(k, &mut e);
                assert_eq!(normal, e.map);
                if b % 37 == 0 {
                    out.truncate(11);
                }
                let end = p.play(&mut out, 11, &e.map);
                assert_eq!(&out[..11], &[29; 11]);
                assert_eq!(&out[11..end], check);
            }
        }
    }
}
