
// P11 only. Compare every queue to the monotone stream W1 reads via Bands.
#[forbid(unsafe_code)]
fn p11_queues(
    o: &Kernel,
    r: &crate::runs::ranks::Ranks,
    cursors: &[usize; 256],
    out: &[u8],
    bits: u32,
) {
    let heads = r.queues.heads.as_ref().unwrap();
    let mask = (1 << bits) - 1;
    let mut k = 0;
    for (a, &start) in cursors.iter().enumerate() {
        let stop = cursors.get(a + 1).copied().unwrap_or(o.bands.len());
        assert_eq!(start, o.rle_meta.aa_band_starts[a] as usize);
        let mut check = vec![0; r.thin.0[a] as usize];
        if !check.is_empty() {
            let mut q = outq::ReaderOf::<CHUNK, STRIDE>::new(out, &r.queues.spill, heads, a);
            q.wire(&mut check, 0);
            assert!(check.windows(2).all(|w| w[0] < w[1]));
        }
        let mut seq = check.into_iter();
        for &b in &o.bands[start..stop] {
            let dst = b.dst() as usize;
            let end = dst + (b.end() - k) as usize;
            for &e in &o.edges[dst..end] {
                assert_eq!(e & mask, seq.next().unwrap());
                assert_eq!(b.code(), e >> bits);
            }
            k = b.end();
        }
        assert!(seq.next().is_none());
    }
    assert_eq!(k, r.m);
}
