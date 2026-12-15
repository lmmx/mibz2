// Compare destination and every used byte in this rank's dictionary word,
// independent of dictionary numbering or deduplication order.
fn canonical(k: &Kernel, n: usize, m: usize, mark: u32, bits: u32) {
    use std::io::Write;
    assert!(k.extra.is_empty() && k.predecessor.is_none());
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::io::stdout().lock());
    for x in [n as u32, m as u32, mark, bits] {
        out.write_all(&x.to_le_bytes()).unwrap();
    }
    for &edge in &k.edges[..m] {
        let dst = edge & ((1 << bits) - 1);
        let id = (edge >> bits) as usize;
        let length = k.lens[id];
        let word = if length == LONG {
            long_word(&k.inline16[id], &k.spelling)
        } else {
            &k.inline16[id][..length as usize]
        };
        out.write_all(&dst.to_le_bytes()).unwrap();
        out.write_all(&(word.len() as u32).to_le_bytes()).unwrap();
        out.write_all(word).unwrap();
    }
    out.flush().unwrap();
}
