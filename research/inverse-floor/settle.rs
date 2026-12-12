use crate::strata::{layer, Deck};
use crate::tape::Tape;
impl Deck {
    pub fn settled<
        const LIMIT: usize,
        const A: usize,
        const B: usize,
        const C: usize,
        const D: usize,
    >(
        &self,
        t: &Tape,
        out: &mut Vec<u8>,
        begin: usize,
        k: mibz2::Kernels,
    ) -> (usize, u32) {
        let mut state = !0u32;
        let mut checked = begin;
        let mut need = begin + t.n + 32;
        if need > out.len() {
            out.resize(need, 0);
        }
        let mut i = 0;
        let mut at = begin;
        let v = &self.ops;
        let s = &t.pool;
        for &[h, sizes] in &self.pages {
            let n = (h & 4095) as usize;
            let a = (sizes & 4095) as usize;
            let b = ((sizes >> 12) & 63) as usize;
            let c = ((sizes >> 18) & 63) as usize;
            let d = (sizes >> 24) as usize;
            let slice = &mut out[at..at + n + 32];
            layer::<A>(v, s, slice, i, a);
            i += a;
            layer::<B>(v, s, slice, i, b);
            i += b;
            layer::<C>(v, s, slice, i, c);
            i += c;
            layer::<D>(v, s, slice, i, d);
            i += d;
            at += n;
            let e = (h >> 12) as usize;
            if e != 0 {
                let count = s[e - 1] as usize;
                let y = out[at - 1];
                need = need - 1 + count;
                if need > out.len() {
                    out.resize(need, 0);
                }
                out[at..at + count].fill(y);
                at += count;
            }
            if LIMIT != 0 && at - checked >= LIMIT {
                let stop = checked + ((at - checked) & !63);
                state = mibz2::crc::update_with(state, &out[checked..stop], k);
                checked = stop;
            }
        }
        assert_eq!((i, at + 32), (v.len(), need));
        (at, !mibz2::crc::update_with(state, &out[checked..at], k))
    }
}
