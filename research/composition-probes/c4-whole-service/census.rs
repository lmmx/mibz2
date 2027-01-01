//! Count eligible groups in encounter order on the stock cycle. Read-only, untimed.
#![forbid(unsafe_code)]
use super::{long_word, Kernel, LONG};

thread_local! {pub(crate) static PLACE: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };}

pub(super) fn count(o: &Kernel, root: u32, bits: u32, m: usize, size: usize, edited: bool) {
    let root = root as usize;
    assert!((96..=1 << 20).contains(&m) && bits <= 20 && root < m && o.lens.len() <= 65536);
    let (mask, mut x, mut prev) = ((1 << bits) - 1, root, root);
    let (mut l, mut q, mut free, mut groups) = (0usize, 0usize, 0usize, 0usize);
    let (mut bytes, mut longs, mut long_bytes, mut literals) = (0usize, 0usize, 0usize, 0usize);
    let mut anchors = 0;
    let mut zeros = 0;
    for k in 0..m {
        assert_eq!(x == root, k == 0);
        let edge = o.edges[x];
        let y = (edge & mask) as usize;
        assert!(y < m);
        let c = (edge >> bits) as usize;
        let width = if o.lens[c] == LONG {
            let width = long_word(&o.inline16[c], &o.spelling).len();
            longs += 1;
            long_bytes += width;
            width
        } else {
            usize::from(o.lens[c])
        };
        bytes += width;
        zeros += usize::from(width == 0);
        literals += usize::from(c < 256);
        let d = (x + m - root) % m;
        let pin = (d * 96).div_ceil(m) * m / 96 == d;
        anchors += usize::from(pin);
        let split = pin || prev == x || (prev > x && y > x);
        free += usize::from(split);
        let literal = usize::from(c < 256);
        let command = 1 - literal;
        let a = l + literal;
        let b = q + command;
        if split || b > 1 || a + 2 * b > 5 {
            groups += 1;
            l = 0;
            q = 0;
        }
        l += literal;
        q += command;
        (prev, x) = (x, y);
    }
    assert_eq!((x, bytes, anchors), (root, size, 96));
    let place = PLACE.get();
    let stage = usize::from(edited);
    let bands = o.bands.len();
    eprintln!("COUNT {place} {stage} {bytes} {m} {bands} {free} {groups} {longs} {long_bytes} {literals} {zeros}");
}
