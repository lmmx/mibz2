//! Fold A: maximal runs -> sorted widths -> simultaneous cuts -> chain labels.
use std::mem::size_of;
const ID: u32 = (1 << 20) - 1;
const STOP: u32 = 1 << 31;
#[derive(Clone, Copy, Default, Debug)]
pub struct Group {
    pub input: u32,
    pub output: u32,
    pub a: u32,
    pub b: u32,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Chain {
    pub head: u32,
    pub end: u32,
    pub width: u32,
    pub pos: u32,
    pub len: u32,
}
#[derive(Default)]
pub struct A {
    pub runs: Vec<u32>,
    pub image: Vec<u64>,
    pub back: Vec<u32>,
    pub groups: Vec<Group>,
    pub tape: Vec<u8>,
    pub chains: Vec<Chain>,
    pub mark: (u32, u32, u32),
    pub primary: (u32, u32),
}
impl A {
    pub fn memory(&self) -> usize {
        4 * (self.runs.capacity() + self.back.capacity())
            + 8 * self.image.capacity()
            + self.groups.capacity() * size_of::<Group>()
            + self.tape.capacity()
            + self.chains.capacity() * size_of::<Chain>()
    }
    #[inline(never)]
    pub fn scatter(&mut self, raw: &[u16], p: u32) {
        self.runs.clear();
        let mut counts = [0usize; 256];
        let mut pos = 0;
        let mut i = 0;
        self.runs.reserve(raw.len());
        while i < raw.len() {
            let x = raw[i];
            let c = (x >> 8) as usize;
            let mut w = (x & 255) as u32;
            i += 1;
            while i < raw.len() && (raw[i] >> 8) as usize == c {
                w += (raw[i] & 255) as u32;
                i += 1
            }
            if p >= pos && p < pos + w {
                self.primary = (self.runs.len() as u32, p - pos)
            }
            pos += w;
            self.runs.push((w << 8) | c as u32);
            counts[c] += 1;
        }
        let mut sum = 0;
        for x in &mut counts {
            let y = *x;
            *x = sum;
            sum += y
        }
        self.image.resize(sum, 0);
        for (i, &r) in self.runs.iter().enumerate() {
            let p = &mut counts[r as u8 as usize];
            self.image[*p] = ((r as u64 >> 8) << 32) | ((r as u8 as u64) << 20) | i as u64;
            *p += 1;
        }
    }
    #[inline(never)]
    pub fn align(&mut self) {
        self.groups.clear();
        self.back.resize(self.runs.len(), 0);
        let mut i = 0;
        let mut j = 0;
        while j < self.runs.len() {
            let x = self.image[i];
            let mut a = (x >> 32) as u32;
            let mut b = self.runs[j] >> 8;
            if a == b {
                self.back[j] = x as u32;
                i += 1;
                j += 1;
            } else {
                let h = i;
                let k = j;
                i += 1;
                j += 1;
                while a != b {
                    if a < b {
                        a += (self.image[i] >> 32) as u32;
                        i += 1
                    } else {
                        b += self.runs[j] >> 8;
                        j += 1
                    }
                }
                self.back[k..j].fill(STOP | self.groups.len() as u32);
                self.groups.push(Group {
                    input: h as u32,
                    output: k as u32,
                    a: (i - h) as u32,
                    b: (j - k) as u32,
                })
            }
        }
    }
    #[inline(never)]
    pub fn pull(&mut self) -> bool {
        self.chains.clear();
        self.tape.clear();
        self.tape.reserve(self.runs.len());
        self.mark = (u32::MAX, 0, 0);
        for g in &self.groups {
            for &x in &self.image[g.input as usize..(g.input + g.a) as usize] {
                let pos = self.tape.len() as u32;
                let mut k = x as u32;
                loop {
                    let i = k & ID;
                    if i == self.primary.0 {
                        self.mark = (
                            self.chains.len() as u32,
                            self.tape.len() as u32 - pos,
                            self.primary.1,
                        )
                    }
                    self.tape.push((k >> 20) as u8);
                    k = self.back[i as usize];
                    if k & STOP != 0 {
                        self.chains.push(Chain {
                            head: i,
                            end: x as u32 & ID,
                            width: (x >> 32) as u32,
                            pos,
                            len: self.tape.len() as u32 - pos,
                        });
                        break;
                    }
                }
            }
        }
        // Any wholly matched cycle stays outside the extracted chains.
        self.tape.len() == self.runs.len()
    }
    pub fn check(&self, raw: &[u16], p: u32) {
        let mut s = Vec::new();
        let mut t = Vec::new();
        let mut ll = Vec::new();
        let mut rank = [0; 257];
        for &rec in raw {
            let c = (rec >> 8) as usize;
            let w = (rec & 255) as usize;
            ll.resize(ll.len() + w, c as u8);
            rank[c + 1] += w
        }
        for i in 1..257 {
            rank[i] += rank[i - 1]
        }
        let mut owner = vec![0; ll.len()];
        for (i, &x) in self.runs.iter().enumerate() {
            let a = s
                .last()
                .map_or(0, |&p: &usize| p + ((self.runs[i - 1] >> 8) as usize));
            let w = (x >> 8) as usize;
            let c = x as u8 as usize;
            owner[a..a + w].fill(i);
            assert!(ll[a..a + w].iter().all(|&b| b == x as u8));
            s.push(a);
            t.push(rank[c]);
            rank[c] += w;
        }
        let mut seen = vec![false; s.len()];
        let mut mass = 0;
        for (j, z) in self.chains.iter().enumerate() {
            let mut i = z.head as usize;
            mass += z.width * z.len;
            for off in (0..z.len).rev() {
                assert!(!seen[i]);
                seen[i] = true;
                assert_eq!(self.tape[(z.pos + off) as usize], self.runs[i] as u8);
                assert_eq!(z.width, self.runs[i] >> 8);
                if s[i] <= p as usize && (p as usize) < s[i] + z.width as usize {
                    assert_eq!(self.mark, (j as u32, off, p - s[i] as u32))
                }
                if off > 0 {
                    let u = owner[t[i]];
                    assert_eq!(s[u], t[i]);
                    i = u
                }
            }
            assert_eq!(z.end, i as u32)
        }
        for g in &self.groups {
            let mut a = t[(self.image[g.input as usize] as u32 & ID) as usize];
            let mut b = s[g.output as usize];
            assert_eq!(a, b);
            for u in g.input..g.input + g.a {
                a += (self.image[u as usize] >> 32) as usize
            }
            for u in g.output..g.output + g.b {
                b += (self.runs[u as usize] >> 8) as usize
            }
            assert_eq!(a, b);
        }
        assert_eq!(mass, ll.len() as u32);
        assert!(seen.into_iter().all(|x| x));
    }
}
