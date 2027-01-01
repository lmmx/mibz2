"""Run in an IW scratch tree only. Extend the release's reference tests, no production changes."""
from pathlib import Path
p = Path("src/open/outq.rs")
s = p.read_text()
i = s.index("        // Test XorReaderOf::wire_xor")
s=s[:i]+'''        // Also exercise the vector dispatch (the existing ReaderOf::wire test
        // uses the scalar filler). Reverse destinations and guard both ends.
        let mut flat = Vec::new();
        let mut cursors = [0; 256];
        let mut expected = vec![0x1234_5678; m as usize + 19];
        for (a, group) in bands.iter().enumerate() {
            cursors[a] = flat.len();
            for &(start, span, pack) in group {
                if span == 0 {
                    continue;
                }
                let end = start + span;
                let dest = 2 + m as usize - end;
                flat.push(crate::open::Band::new(end as u32, dest as u32, pack >> bits));
                expected[dest..dest+span].copy_from_slice(&ref_fwd[start..end]);
            }
        }
        for extra in [2, 19] {
            let mut got = vec![0x1234_5678; m as usize + extra];
            crate::open::wire_fwd_edges::<C, S, _>(
                out.as_slice(), &spill, &heads, &flat, &cursors, bits,
                false, &mut got, &mut [], &mut Default::default(),
            );
            assert_eq!(got, expected[..got.len()]);
        }

'''+s[i:]
p.write_text(s)
p = Path('src/open/endpoint/out_scratch_flat.rs')
s = p.read_text()
i = s.index('    /// Small enough for Miri: every branch')
s=s[:i]+'''    #[test]
    fn every_exit_at_small_widths() {
        let mut g = Rng(542);
        let mut count = 0;
        for k in 1..=12 {
            for i in 0..48 {
                let c = case(&mut g, k, 7, 8192, i % 2 == 0);
                // Check the live ring in both directions even at intermediate exits.
                let mut left = c.rows;
                while left != 0 {
                    if same(&c, c.rows - left) { break; }
                    count += 1;
                    let (_, _, _, _, _, a) = run(&c, c.rows - left, false);
                    let x = Narrow::prev(&a, 0, 0) as usize;
                    let y = Narrow::prev(&a, 0, 1) as usize;
                    let w = a[4*x+2].min(a[4*y+2]);
                    assert!(w > 0 && w <= left);
                    left -= w;
                }
                same(&c, c.rows);
            }
        }
        eprintln!("compared {count} intermediate states");
    }

'''+s[i:]
p.write_text(s)
