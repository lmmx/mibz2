use crate::lap::Lap;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Tape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl Tape {
    pub fn from(l: &Lap, kind: usize, crc: u32) -> Self {
        let mut t = Self {
            n: l.bytes.len(),
            crc,
            ..Self::default()
        };
        if kind == 0 {
            t.pool.extend_from_slice(&l.bytes);
            return t;
        }
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut put = |w: &[u8], literal: bool| {
            if w.is_empty() {
                return;
            }
            let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
                p
            } else {
                let p = t.pool.len();
                t.pool.extend_from_slice(w);
                if !literal {
                    dict.insert(w.to_vec(), p);
                }
                p
            };
            for chunk in w.chunks(32) {
                t.ops.push(((pos << 6) | chunk.len()) as u32);
                pos += chunk.len();
            }
        };
        if kind == 1 {
            let mut from = 0;
            for (i, &width) in l.widths.iter().enumerate() {
                if width <= 16 {
                    put(&l.bytes[from..=i], false);
                    from = i + 1;
                }
            }
            put(&l.bytes[from..], false);
        } else {
            l.pairs(8, 8, |x, y| {
                put(x, true);
                put(y, false);
            });
        }
        t.pool.extend_from_slice(&[0; 32]);
        t
    }
    pub fn supply(&self, buf: &mut Vec<u8>) {
        let n = self.n;
        buf.resize(n + 32, 0);
        if self.ops.is_empty() {
            buf[..n].copy_from_slice(&self.pool);
        } else {
            let mut x = 0;
            for &op in &self.ops {
                let p = (op >> 6) as usize;
                buf[x..x + 32].copy_from_slice(&self.pool[p..p + 32]);
                x += (op & 63) as usize;
            }
            assert_eq!(x, n);
        }
        buf.truncate(n);
    }
}
