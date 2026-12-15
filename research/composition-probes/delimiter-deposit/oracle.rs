// The move-to-front input associated with a literal is the nonzero
// rank + 1, an opening uses 1 (the identity). The assigned width
// includes the *next* literal as its high bit. No letters are supplied.
#[derive(Default)]
pub(crate) struct Given {
    pub ranks: Vec<u8>,
    pub sizes: Vec<u32>,
    pub words: Vec<u32>,
    pub n: usize,
}

impl Given {
    pub fn new(z: &crate::block::CompactSymbols) -> Self {
        let mut d = Self::default();
        let mut rank = 1u8;
        let mut len = 0u32;
        let mut shift = 0;
        for s in z.syms.bytes.iter().copied().chain([255]) {
            if s < 2 {
                len |= (s as u32) << shift;
                shift += 1;
            } else {
                let w = len + (1u32 << shift) - u32::from(rank == 1);
                if w > 0 {
                    d.ranks.push(rank);
                    d.sizes.push(w << 8);
                    d.words.push((w << 8) | u32::from(rank));
                    d.n += w as usize;
                }
                rank = s;
                shift = 0;
                len = 0;
            }
        }
        d
    }
}

pub(crate) fn supplied(
    z: &crate::block::CompactSymbols,
    d: &Given,
    f: &mut Runs,
    k: Kernels,
    separate: bool,
) -> Option<usize> {
    assert!(front_fast(k));
    // SAFETY: no other caller than the benchmark. Given is derived
    // from the accepted block. Every input rank is checked below.
    unsafe {
        if separate {
            dense_given::<true>(z, d, f)
        } else {
            dense_given::<false>(z, d, f)
        }
    }
    Some(d.n)
}
