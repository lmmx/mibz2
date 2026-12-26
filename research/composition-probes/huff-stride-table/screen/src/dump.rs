//! The capture's blocks (`../../capture.patch`), and each used book's code lengths recovered
//! from its canonical arrays, so that every arm can be charged for construction.
use crate::a::bits::Reg;
use crate::a::huff::Huff;

pub(crate) const MAX_GROUPS: usize = 6;

pub(crate) struct Block {
    pub(crate) runs: Vec<(u8, u16)>,
    pub(crate) tables: Box<[Huff; MAX_GROUPS]>,
    /// empty for a book no selector names
    pub(crate) lens: [Vec<u8>; MAX_GROUPS],
    pub(crate) n_sel: usize,
    pub(crate) r0: Reg,
    pub(crate) data: Vec<u8>,
    pub(crate) end: Reg,
    pub(crate) ok: bool,
}

/// The code lengths a canonical table was built from
fn lens_of(h: &Huff) -> Vec<u8> {
    let alpha = h.alpha as usize;
    let mut lens = vec![0u8; alpha];
    let (mut idx, mut zn, mut code) = (0usize, h.min_len as usize, 0i32);
    while idx < alpha {
        while code <= h.limit[zn] {
            lens[h.perm[idx] as usize] = zn as u8;
            idx += 1;
            code += 1;
        }
        code <<= 1;
        zn += 1;
    }
    lens
}

pub(crate) fn load(path: &str, out: &mut Vec<Block>) {
    let d = std::fs::read(path).unwrap();
    let mut i = 0usize;
    macro_rules! rd {
        ($t:ty) => {{
            let n = std::mem::size_of::<$t>();
            let v = <$t>::from_le_bytes(d[i..i + n].try_into().unwrap());
            i += n;
            v
        }};
    }
    while i < d.len() {
        assert_eq!(&d[i..i + 4], b"HLC1");
        i += 4;
        let n_runs = rd!(u32) as usize;
        let mut runs = Vec::with_capacity(n_runs);
        for _ in 0..n_runs {
            let g = d[i];
            i += 1;
            runs.push((g, rd!(u16)));
        }
        let used = d[i];
        i += 1;
        let mut tables: Box<[Huff; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| Huff::default()));
        let mut lens: [Vec<u8>; MAX_GROUPS] = Default::default();
        for g in 0..MAX_GROUPS {
            if (used >> g) & 1 != 0 {
                tables[g] = Huff::from_dump(&d, &mut i);
                lens[g] = lens_of(&tables[g]);
            }
        }
        let buf = rd!(u64);
        let live = rd!(u32);
        let orig_len = rd!(u64) as usize;
        let dumped = rd!(u64) as usize;
        // zeros past the bytes the decode read, as far as any decision of the driver looks
        let len = orig_len.min(dumped + 18_002 * 125 + 64);
        let mut data = vec![0u8; len];
        data[..dumped].copy_from_slice(&d[i..i + dumped]);
        i += dumped;
        let end = Reg { pos: rd!(u64) as usize, buf: rd!(u64), live: rd!(u32) };
        let ok = d[i] != 0;
        i += 1;
        let n_sel = runs.iter().map(|r| r.1 as usize).sum();
        out.push(Block { runs, tables, lens, n_sel, r0: Reg { pos: 0, buf, live }, data, end, ok });
    }
}

/// A block's symbols by the canonical bit-at-a-time decoder, its end excluded
pub(crate) fn reference(b: &Block) -> Vec<u16> {
    let mut br = crate::a::bits::Bits::of(&b.data, b.r0);
    let mut out = Vec::new();
    for &(g, n) in &b.runs {
        let t = &b.tables[g as usize];
        for _ in 0..n as usize * crate::a::huff::GROUP {
            let s = t.decode_slow(&mut br).unwrap();
            if s == t.eob {
                return out;
            }
            out.push(s);
        }
    }
    out
}
