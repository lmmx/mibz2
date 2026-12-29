fn dump_fixture(k: &Kernel, r: &crate::runs::ranks::Ranks, out: &[u8], bits: u32) {
    let mut b = Vec::new();
    macro_rules! w {
        ($v:expr) => {
            b.extend_from_slice(&($v as u32).to_le_bytes())
        };
    }
    w!(r.n);
    w!(r.m);
    w!(r.mark);
    w!(r.strips.len() / 3);
    w!(k.bands.len());
    w!(bits);
    w!(k.lens.len());
    for &x in r.thin.0.iter().chain(r.rows.0.iter()).chain(&r.strips) {
        w!(x);
    }
    for (a, &n) in r.thin.0.iter().enumerate() {
        if n > 0 {
            let mut q = vec![0u32; n as usize];
            outq::ReaderOf::<CHUNK, STRIDE>::new(
                out,
                &r.queues.spill,
                r.queues.heads.as_ref().unwrap(),
                a,
            )
            .wire(&mut q, 0);
            for x in q {
                w!(x);
            }
        }
    }
    for &x in &k.bands {
        w!(x.end());
        w!(x.dst());
        w!(x.code());
    }
    for &x in &k.edges[..r.m as usize] {
        w!(x);
    }
    for (&l, s) in k.lens.iter().zip(&k.inline16) {
        let bytes = if l == LONG {
            long_word(s, &k.spelling)
        } else {
            &s[..l as usize]
        };
        w!(bytes.len());
        b.extend_from_slice(bytes);
    }
    use std::io::Write;
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(std::env::var("DUMP").unwrap())
        .unwrap()
        .write_all(&b)
        .unwrap();
}
