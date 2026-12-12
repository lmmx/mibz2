pub(super) fn capture(
    k: &mut super::Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
) -> Option<Vec<u16>> {
    let mut s = Supply {
        edges: &mut k.edges[..m],
        slots: &k.inline16,
        lens: &k.lens,
        spelling: &k.spelling,
        n,
        mark,
        bits,
    };
    if !k.segments.build(&mut s) {
        return None;
    }
    let mut ids = Vec::with_capacity(m);
    for x in k.segments.get() {
        ids.extend_from_slice(x);
    }
    assert_eq!(ids.len(), m);
    Some(ids)
}
