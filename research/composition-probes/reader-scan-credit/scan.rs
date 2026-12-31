// Appended to a private copy of src/lib.rs. One binary for both arms.
fn main() {
    use std::time::Instant;
    use stream::{Ahead, CompactEvent, Scanner, SliceSource};
    for path in std::env::args().skip(1) {
        let input = std::fs::read(&path).unwrap();
        // Full untimed compact differential, including every patched symbol.
        let mut a = Scanner::new(SliceSource(&input));
        let mut b = Scanner::new(SliceSource(&input));
        let mut lane = Ahead::default();
        let (mut x, mut y) = (block::SymBuf::default(), block::SymBuf::default());
        loop {
            match (
                a.next_compact(x).unwrap(),
                b.next_ahead(y, Some(&mut lane)).unwrap(),
            ) {
                (CompactEvent::Done, CompactEvent::Done) => break,
                (
                    CompactEvent::Block {
                        index: i,
                        bit: p,
                        end: e,
                        level: l,
                        stream: r,
                        symbols: u,
                    },
                    CompactEvent::Block {
                        index: j,
                        bit: q,
                        end: f,
                        level: m,
                        stream: t,
                        symbols: v,
                    },
                ) => {
                    assert_eq!(
                        (i, p, e, l, r, u.crc, u.orig_ptr, u.eob, u.max_len),
                        (j, q, f, m, t, v.crc, v.orig_ptr, v.eob, v.max_len)
                    );
                    assert_eq!(u.seq_to_unseq, v.seq_to_unseq);
                    assert_eq!(u.syms, v.syms);
                    (x, y) = (u.syms, v.syms);
                }
                _ => panic!("different EOF"),
            }
        }
        drop((a, b, lane));
        let mut reference = None;
        for pair in 0..8 {
            for enabled in [pair % 2 != 0, pair % 2 == 0] {
                let start = Instant::now();
                let mut scan = Scanner::new(SliceSource(&input));
                let mut ahead = enabled.then(Ahead::default);
                let mut buf = block::SymBuf::default();
                let (mut blocks, mut syms, mut check) = (0, 0, 0u64);
                while let CompactEvent::Block {
                    index,
                    bit,
                    end,
                    level,
                    stream,
                    symbols,
                } = scan.next_ahead(buf, ahead.as_mut()).unwrap()
                {
                    buf = symbols.syms;
                    blocks += 1;
                    syms += buf.bytes.len();
                    check = check.rotate_left(7)
                        ^ index
                        ^ bit
                        ^ end
                        ^ stream
                        ^ level as u64
                        ^ symbols.crc as u64
                        ^ symbols.orig_ptr as u64;
                    std::hint::black_box(&buf);
                }
                let hits = ahead.as_ref().map_or(0, |a| a.accepted);
                let moved = ahead.as_ref().map_or(0, |a| a.transferred);
                drop((scan, ahead));
                let ns = start.elapsed().as_nanos();
                let signature = (blocks, syms, check);
                assert_eq!(*reference.get_or_insert(signature), signature);
                println!("{path} {pair} {enabled} {blocks} {hits} {moved} {syms} {check} {ns}");
            }
        }
    }
}
