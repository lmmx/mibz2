// s..t is between compulsory seams. Handle the free terminal separately.
pub fn fits(d: usize, w: usize, b: usize) -> bool {
    d <= d / w * b
}
pub fn threshold(w: usize, b: usize) -> usize {
    assert!(w > 0 && w < b);
    w * ((w - 1).div_ceil(b - w)).max(1)
}
pub fn extend(d: usize, w: usize, b: usize) -> usize {
    if fits(d, w, b) {
        0
    } else {
        w - d % w
    }
}
pub fn feasible(s: usize, t: usize, w: usize, b: usize) -> bool {
    t - s <= (t / w - s / w) * b
}
pub fn positions(
    s: usize,
    t: usize,
    w: usize,
    b: usize,
    last: bool,
    mut add: impl FnMut(usize, usize),
) {
    if s == t {
        return;
    }
    let first = s / w;
    let end = if last { t.div_ceil(w) } else { t / w };
    debug_assert!(t > s && end > first && t - s <= (end - first) * b);
    add(first, s);
    for j in first + 1..end {
        let z = (j * w).max(t.saturating_sub((end - j) * b));
        add(j, z);
    }
}
