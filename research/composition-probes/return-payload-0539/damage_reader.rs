// Reuse dirty storage, vector of 256 exceptions and table scratches, including across errors.
pub(crate) fn crosscheck(mut data: &[u8]) {
    let mut a = ScanScratch::default();
    let mut b = ScanScratch::default();
    let mut pos = vec![u32::MAX; 32];
    let mut syms = SymBuf::default();
    let mut storage = vec![0xa7u8; MAX_SYMS + 128];
    let mut counts = [0usize; 6];
    while !data.is_empty() {
        let id = crate::asu(&mut data);
        let len = crate::asu(&mut data);
        let (z, rest) = data.split_at(len);
        data = rest;
        if !z.starts_with(b"BZh") || z.len() < 4 || !(b'1'..=b'9').contains(&z[3]) {
            continue;
        }
        let level = u32::from(z[3] - b'0');
        let mut p = Bits::at(z, 32);
        let mut q = Bits::at(z, 32);
        let control =
            read_item_compact_with_scratch(&mut p, level, std::mem::take(&mut syms), &mut a);
        let borrowed = read_in_words(
            &mut q,
            level,
            &mut storage[64..64 + MAX_SYMS],
            std::mem::take(&mut pos),
            &mut b,
        );
        match (control, borrowed) {
            (Ok((CompactItem::Block(x), _)), Some(y)) => {
                assert_eq!(x.crc, y.crc);
                assert_eq!(x.orig_ptr, y.orig_ptr);
                assert_eq!(x.max_len, y.max_len);
                assert_eq!(x.seq_to_unseq, y.seq_to_unseq);
                assert_eq!(x.eob, y.eob);
                assert!(
                    x.syms.bytes[..] == y.syms.bytes[..] && x.syms.pos256 == y.syms.pos256,
                    "reader {id}"
                );
                counts[0] += 1;
                counts[3] += x.syms.bytes.len();
                counts[4] += x.syms.pos256.len();
                counts[5] += usize::from(!x.syms.pos256.is_empty());
                syms = x.syms;
                let freed = y.retire();
                assert_eq!(freed.syms.bytes.capacity(), 0);
                pos = freed.syms.pos256;
            }
            (Ok((CompactItem::End(_), _)), None) => counts[1] += 1,
            (Err((_, s)), None) => {
                syms = s;
                counts[2] += 1
            }
            _ => panic!("reader status mismatch {id}"),
        }
        assert_eq!(p.bit_pos(), q.bit_pos());
        assert_eq!(p.overran(), q.overran());
        assert_eq!(storage[..64], [0xa7; 64]);
        assert_eq!(storage[MAX_SYMS + 64..], [0xa7; 64]);
    }
    assert!(counts[4] > 0 && counts[2] > 0);
    eprintln!("reader blocks,ends,errors,bytes,patches,patched-blocks {counts:?}");
}
