/// Consume only the final, live first-return strings. In the nonliteral
/// alphabet, the code minus 256 *is* the record offset in octets of eight
/// bytes. Two little-endian bytes give the extra spelling beyond a singleton.
/// A rejection reuses the intact live list and OSF tape for the stock seal.
fn seal_addresses<L: Links>(
    live: &[u32],
    tape: &FlatSlice<'_>,
    bands: &mut Vec<Band>,
    book: &mut Vec<u8>,
    thin: &[u32; 256],
    m: usize,
    n: u32,
) -> Option<[usize; 256]> {
    const BOOK: usize = 128 * 1024;
    if m < 65_536 {
        return None;
    }
    let bits = u32::BITS - (m as u32 - 1).leading_zeros();
    let stop = (u32::MAX >> bits).min(u32::from(u16::MAX));
    if book.len() < BOOK {
        book.try_reserve_exact(BOOK - book.len()).ok()?;
        book.resize(BOOK, 0);
    }
    let mut cursors = [0; 256];
    let mut id = L::next(live, 0, 0);
    let mut in_node = 0;
    let mut k = 0;
    let mut emitted = 0u64;
    let mut end_book = 0usize;
    for a in 0..256 {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let base = id as usize * L::STRIDE;
            let node_width = live[base + L::STRIDE - 2];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = live[base + L::BOTTOM] + in_node;
            let (p, wlen) = tape.get(live[base + L::STRIDE - 1]);
            let code = if wlen == 0 {
                a as u32
            } else {
                let at = end_book;
                let code = 256 + (at / 8) as u32;
                if code >= stop || wlen > usize::from(u16::MAX) || at + wlen + 3 + 64 > BOOK {
                    return None;
                }
                let record = &mut book[at..at + wlen + 3];
                record[..2].copy_from_slice(&(wlen as u16).to_le_bytes());
                record[2..wlen + 2].copy_from_slice(tape.bytes(p, wlen));
                record[wlen + 2] = a as u8;
                end_book = (at + wlen + 3 + 7) & !7;
                code
            };
            emitted += u64::from(width) * (wlen + 1) as u64;
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = L::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    // Together with the tour's complete single-cycle certificate, this
    // makes the entire expansion safe to commit after overwriting links.
    (emitted == u64::from(n)).then_some(cursors)
}
