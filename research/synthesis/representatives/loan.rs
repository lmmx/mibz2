#![forbid(unsafe_code)]
use super::packet::{Carry, Packet, Powers, NULL};
use mibz2::Sheet;
use safe_arch::*;
#[derive(Default, Clone)]
pub struct Loan {
    pub ops: Vec<u16>,
    pub literals: Vec<u8>,
}
const fn masks() -> [u64; 9] {
    let mut v = [0u64; 9];
    let mut i = 0;
    while i < 8 {
        v[i + 1] = (v[i] << 8) | 255;
        i += 1;
    }
    v
}
const MASK: [u64; 9] = masks();

// Each iteration consumes at most one reference and 8 literals.
// A short final vector gets the same stop mask from the padding.
#[inline(always)]
fn eight(ids: &[u16]) -> m128i {
    if ids.len() >= 8 {
        let a: [u16; 8] = ids[..8].try_into().unwrap();
        m128i::from(a)
    } else {
        let mut a = [256u16; 8];
        a[..ids.len()].copy_from_slice(ids);
        m128i::from(a)
    }
}
#[inline(always)]
pub fn pop(ids: &[u16], h: &[u64]) -> (usize, Packet) {
    let j = ids[0] as usize;
    let tag = h[j];
    let front = usize::from(j >= 256);
    let x = eight(&ids[front..]);
    let mask = move_mask_i8_m128i(cmp_gt_mask_i16_m128i(x, m128i::from([255i16; 8]))) as u32;
    let r = ((mask | 65536).trailing_zeros() >> 1) as usize;
    let [a, _]: [u64; 2] = pack_i16_to_u8_m128i(x, x).into();
    (
        front + r,
        Packet {
            literals: (a & MASK[r]).swap_bytes(),
            high: tag ^ NULL[r],
        },
    )
}

impl Loan {
    pub fn resident(&self) -> usize {
        2 * self.ops.len() + self.literals.len()
    }
    #[inline(always)]
    pub fn start(&mut self, n: usize) {
        self.ops.clear();
        self.literals.clear();
        self.literals.resize(n + 8, 0);
    }
    #[inline(always)]
    pub fn issue(&mut self, at: &mut usize, p: Packet) {
        self.ops.push((p.high >> 48) as u16);
        self.literals[*at..*at + 8].copy_from_slice(&p.literals.to_be_bytes());
        *at += p.r();
    }
    pub fn encode(&mut self, packets: &[Packet], m: usize) {
        self.start(m);
        let mut at = 0;
        for &p in packets {
            self.issue(&mut at, p);
        }
        self.literals.truncate(at + 8);
    }
    #[inline(never)]
    pub fn checked(&mut self, g: &Powers, s: &Sheet, h: &[u64]) -> u32 {
        self.start(s.ids.len());
        let mut at = 0;
        let mut c = Carry::new(!0);
        let mut i = 0;
        while i < s.ids.len() {
            let (d, p) = pop(&s.ids[i..], h);
            c.put(g, p);
            self.issue(&mut at, p);
            i += d;
        }
        self.literals.truncate(at + 8);
        !c.finish()
    }
    #[inline(never)]
    pub fn write(&self, s: &Sheet, out: &mut Vec<u8>) {
        out.resize(s.n + 24, 0);
        let mut j = 0;
        let mut t = 0;
        for &x in &self.ops {
            let id = (x >> 4) as usize;
            let r = (x & 15) as usize;
            if s.lens[id] <= 16 {
                out[j..j + 16].copy_from_slice(&s.slots[id]);
                j += if id == 0 { 0 } else { s.lens[id] as usize };
            } else {
                let x = s.lookup(id);
                out[j..j + x.len()].copy_from_slice(x);
                j += x.len();
            }
            out[j..j + 8].copy_from_slice(&self.literals[t..t + 8]);
            j += r;
            t += r;
        }
        assert_eq!(j, s.n);
        assert_eq!(t + 8, self.literals.len());
        out.truncate(j);
    }
}
#[inline(never)]
pub fn generate<const SAVE: bool>(g: &Powers, s: &Sheet, h: &[u64], out: &mut Vec<Packet>) -> u32 {
    let mut j = 0;
    let mut c = Carry::new(!0);
    out.clear();
    while j < s.ids.len() {
        let (d, p) = pop(&s.ids[j..], h);
        c.put(g, p);
        if SAVE {
            out.push(p);
        }
        j += d;
    }
    !c.finish()
}
