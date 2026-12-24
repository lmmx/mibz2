//! Semantics-only accounting across the 16-byte spelling threshold.
//! The source of edits is the original ordered byte walk. No inference
//! from aggregate expansion. No discovery or edit savings claimed.
use crate::{eliminate::Counts, phrase::Column};

#[derive(Default)]
struct Rle {
    last: u8,
    rep: u8,
    edits: usize,
    output: usize,
}
impl Rle {
    fn feed(&mut self, a: u8) {
        if self.rep == 4 {
            self.edits += 1;
            self.output += usize::from(a);
            self.rep = 0;
        } else {
            self.rep = if self.last == a { self.rep + 1 } else { 1 };
            self.output += 1;
        }
        self.last = a;
    }
}

pub fn census(u: &Column, c: Counts, bytes: &[u8], out_len: usize) -> [usize; 9] {
    let mut occ = vec![0; u.words.len()];
    for r in &u.runs {
        occ[r.id] += r.width;
    }
    let mut x = 0;
    for v in &mut occ {
        let end = x + *v;
        *v = x;
        x = end;
    }
    let mut psi = vec![(0u32, 0u32); u.n];
    let mut z = 0;
    for r in &u.runs {
        for _ in 0..r.width {
            let thin = r.width <= 16 || z == u.p;
            psi[occ[r.id]] = (r.id as u32, z as u32 | ((thin as u32) << 31));
            occ[r.id] += 1;
            z += 1;
        }
    }
    // Counterfactual simple-cycle use only. The byte oracle handles arbitrary cycles.
    let mut rle = Rle::default();
    let mut start = 0;
    let mut end = 0;
    let mut sealed = 0;
    let mut long = 0;
    let (mut cut_long, mut new_long, mut long_bytes, mut promotions, mut demotions) =
        (0, 0, 0, 0, 0);
    let mut x = u.p;
    for i in 0..u.n {
        let (id, tag) = psi[x];
        x = (tag & 0x7fff_ffff) as usize;
        assert_eq!(x == u.p, i + 1 == u.n);
        let wlen = u.words[id as usize].len();
        end += wlen;
        if tag >> 31 != 0 {
            let coded_len = end - start;
            long += usize::from(coded_len > 16);
            let begin = start.saturating_sub(u.skip);
            let stop = end - u.skip;
            let before = rle.output;
            for &a in &bytes[begin..stop] {
                rle.feed(a);
            }
            let len = rle.output - before;
            cut_long += usize::from(stop - begin > 16);
            new_long += usize::from(len > 16);
            if len > 16 {
                long_bytes += len;
            }
            promotions += usize::from(stop - begin <= 16 && len > 16);
            demotions += usize::from(stop - begin > 16 && len <= 16);
            start = end;
            sealed += 1;
        }
    }
    assert_eq!(
        (sealed, long, end, start),
        (c.m, c.long_spells, bytes.len(), bytes.len())
    );
    let before = rle.output;
    for &a in &bytes[end - u.skip..] {
        rle.feed(a);
    }
    let tail = rle.output - before;
    if tail > 16 {
        new_long += 1;
        long_bytes += tail;
    }
    assert_eq!(rle.output, out_len);
    assert!(rle.rep < 4);
    [
        sealed, long, cut_long, promotions, demotions, new_long, long_bytes, rle.edits, tail,
    ]
}
