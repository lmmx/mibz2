//! A conservative prefix filter pays the last rank operation at the
//! actual transfer. No exact count positions enter its output.
use crate::enclosure::Cover;
pub fn replay(s: &Cover, stream: impl Iterator<Item = (u8, u32)>, mut flag: impl FnMut(u32, u32)) {
    let possible = s.equal(3);
    let mut rank = s.c;
    let mut x = 0;
    for (letter, w) in stream {
        let a = letter as usize;
        let y = rank[a];
        let (lo, hi) = possible[a];
        let begin = lo.max(x);
        let end = hi.min(x + w);
        if begin < end {
            flag(y + (begin - x), y + (end - x));
        }
        x += w;
        rank[a] += w;
    }
    debug_assert_eq!(&rank[..256], &s.c[1..]);
}
