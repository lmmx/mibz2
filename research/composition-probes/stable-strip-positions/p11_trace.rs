
// Diagnostic only. Prefixes and unsorted hits are not read by any decoder.
#[forbid(unsafe_code)]
fn prefix_trace(o: &Kernel, n: usize, m: usize, bits: u32) {
    use std::io::Write;
    let mut v = Vec::new();
    let mut word = |x: u32| v.extend_from_slice(&x.to_le_bytes());
    word(0x00313150);
    word(n as u32);
    word(m as u32);
    word(bits);
    word(o.bands.len() as u32);
    word(o.lens.len() as u32);
    word(o.rle_meta.suffix_bands.len() as u32);
    for &x in o.rle_meta.ret_start.iter().chain(&o.rle_meta.aa_band_starts) {
        word(x);
    }
    for &e in &o.edges[..m] {
        word(e);
    }
    for b in &o.bands {
        word(b.end());
        word(b.dst());
        word(b.code());
    }
    for i in 0..o.lens.len() {
        let s = word_slice(i as u32, &o.lens, &o.inline16, &o.spelling);
        assert!(!s.is_empty());
        let len = s.len().min(3);
        let mut p = [0; 4];
        p[..len].copy_from_slice(&s[..len]);
        word(s.len() as u32);
        word(u32::from_le_bytes(p));
    }
    for b in &o.rle_meta.suffix_bands {
        word(b.dst);
        word(b.span);
        word(u32::from(b.a));
        word(u32::from(b.max_j));
    }
    std::io::stdout().lock().write_all(&v).unwrap();
}

#[forbid(unsafe_code)]
fn prefix_hits(aa: usize, through: usize, hits: &[Hit]) {
    use std::io::Write;
    let mut v = Vec::new();
    for n in [aa, through, hits.len()] {
        v.extend_from_slice(&(n as u32).to_le_bytes());
    }
    for h in hits {
        for x in [h.row, h.j, u32::from(h.letter)] {
            v.extend_from_slice(&x.to_le_bytes());
        }
    }
    std::io::stdout().lock().write_all(&v).unwrap();
}
