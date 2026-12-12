#![forbid(unsafe_code)]
use super::{outq, Band, INLINE};
const BASE: usize = 2048;
const ALIAS: usize = 1792;
const EXTRA: usize = 128 * 127 / 2;
pub(super) const LEN: usize = BASE + EXTRA;
pub(super) const STEP: usize = 512;
#[derive(Default)]
pub(super) struct Dictionary {
    pub active: bool,
    pub slots: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
}
impl Dictionary {
    #[inline(never)]
    pub(super) fn init(&mut self, slots: &[[u8; INLINE]], lens: &[u8]) {
        assert!(lens.len() <= ALIAS && lens.len() == slots.len());
        if self.lens.is_empty() {
            self.slots.resize(LEN, [0; INLINE]);
            self.lens.resize(LEN, 2);
            for a in 0..128usize {
                self.slots[ALIAS + a][0] = a as u8;
                self.lens[ALIAS + a] = 1;
                for b in 0..a {
                    let i = BASE + a * (a - 1) / 2 + b;
                    self.slots[i][0] = a as u8;
                    self.slots[i][1] = b as u8;
                }
            }
        }
        self.slots[..lens.len()].copy_from_slice(slots);
        self.lens[..lens.len()].copy_from_slice(lens);
        self.active = true;
    }
}
#[inline(always)]
fn retire(e: &mut [u32], dst: usize, len: usize, bits: u32, w: u32) {
    let pack = w << bits;
    let mask = (1u32 << bits) - 1;
    let add = (BASE as u32 + w * (w - 1) / 2) << bits;
    // The high tag can be below pack only where a lower literal
    // was already installed. No overlap with the current band.
    for i in dst..dst + len {
        let original = e[i];
        let next = (original & mask) as usize;
        let rhs = e[next];
        let combined = rhs.wrapping_add(add);
        e[i] = if rhs < pack { combined } else { original };
    }
}
#[inline(never)]
pub(super) fn wire<const C: usize, const S: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    begins: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
    mark: u32,
) {
    let mut k = 0;
    edges.fill(!0);
    for a in 0..256 {
        let r = begins.get(a + 1).copied().unwrap_or(bands.len());
        let bs = &bands[begins[a]..r];
        if bs.is_empty() {
            continue;
        }
        let mut q = outq::ReaderOf::<C, S>::new(out, spill, heads, a);
        for &b in bs {
            let end = b.end() as usize;
            let n = end - k;
            let i = b.dst() as usize;
            let w = b.code();
            let pack = w << bits;
            q.wire(&mut edges[i..i + n], pack);
            k = end;
            if w >= 128 {
                continue;
            }
            if !cfg!(idle) && w >= if cfg!(high) { 58 } else { 1 } {
                retire(edges, i, n, bits, w);
            }
            // A protected start must never be folded by its future
            // predecessor. A combined tag has that property already.
            let mut h = (mark as usize).wrapping_sub(i) & (STEP - 1);
            while h < n {
                let z = &mut edges[i + h];
                if (*z >> bits) == w {
                    *z += (ALIAS as u32) << bits;
                }
                h += STEP;
            }
        }
    }
    assert!(k == edges.len());
    #[cfg(audit)]
    {
        let count = edges
            .iter()
            .filter(|&&z| (z >> bits) >= BASE as u32)
            .count();
        let alias = edges
            .iter()
            .filter(|&&z| ((ALIAS as u32)..(BASE as u32)).contains(&(z >> bits)))
            .count();
        eprintln!("sub {} {} {} {}", edges.len(), mark, count, alias);
    }
}
