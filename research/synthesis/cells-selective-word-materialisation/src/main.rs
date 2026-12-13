#[allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]
mod kernel {
    include!(concat!(env!("OUT_DIR"), "/rauzy_kernel.rs"));
    include!("selected.rs");

    pub fn check(l: &[u8], p: u32) -> Option<[u64; 2]> {
        if l.is_empty() || p as usize >= l.len() {
            return None;
        }
        let mut counts = [0u32; 256];
        for &c in l {
            counts[c as usize] += 1;
        }
        let mut tt = TVector::new();
        build(l, &counts, &mut tt);
        let mut expected = Vec::new();
        walk(&tt, p, &mut expected);
        let mut recs = Vec::new();
        records(l, &mut recs);
        let mut reference = None;
        let mut reference_end = 0;
        let mut reference_alloc = 0;
        let mut result = [0; 2];
        for arm in 0..3 {
            let mut k = Kernel::default();
            k.slots(l.len(), &recs, p);
            let mut ops = [0; 2];
            let product = match arm {
                0 => k.induce_cells::<true>(),
                1 => k.selected_cells::<false>(&mut ops),
                _ => k.selected_cells::<true>(&mut ops),
            };
            if arm == 0 {
                reference = Some(product);
                reference_end = k.rule_end;
                reference_alloc = k.buf.capacity();
            } else {
                assert_eq!(Some(product), reference, "root/cells arm={arm}");
                assert_eq!(k.rule_end, reference_end);
                assert_eq!(k.buf.capacity(), reference_alloc);
                assert_eq!(ops[0] + ops[1], product.2);
                if arm == 2 {
                    assert_eq!(ops, result);
                }
                result = ops;
            }
            let mut out: Vec<u8> = expected.iter().map(|&v| !v).collect();
            k.write_cells(product.0, product.1, l.len(), &mut out);
            assert_eq!(out, expected, "bytes arm={arm} n={} p={p}", l.len());
        }
        Some(result)
    }
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        exhaustive();
        return;
    }
    use mibz2::stream::{Event, Scanner, SliceSource};
    use mibz2::{mtf, Kernels};
    println!("file\tblock\trows\tsmall\tlong\tremoved_read_bytes\tremoved_write_bytes\texact");
    for path in paths {
        let data = std::fs::read(&path).unwrap();
        let mut scanner = Scanner::new(SliceSource(&data));
        let mut col = Vec::new();
        let mut counts = [0; 256];
        let mut syms = Vec::new();
        let mut block = 0;
        while let Event::Block { symbols: b, .. } = scanner.next(std::mem::take(&mut syms)).unwrap()
        {
            mtf::mtf(&b, &mut col, &mut counts, Kernels::detect()).unwrap();
            let [small, long] = kernel::check(&col, b.orig_ptr).unwrap();
            println!(
                "{path}\t{block}\t{}\t{small}\t{long}\t{}\t{}\ttrue",
                col.len(),
                long * 32,
                small * 16 + long * 32
            );
            syms = b.syms;
            block += 1;
        }
    }
}

fn exhaustive() {
    assert_eq!(kernel::check(&[], 0), None);
    assert_eq!(kernel::check(&[0], 1), None);
    let mut cases = 0;
    for (alphabet, limit) in [(2usize, 10), (3, 7)] {
        for n in 1..=limit {
            for mut code in 0..alphabet.pow(n as u32) {
                let mut col = vec![0; n];
                for x in &mut col {
                    *x = (code % alphabet) as u8;
                    code /= alphabet;
                }
                for p in 0..n {
                    kernel::check(&col, p as u32).unwrap();
                    cases += 1;
                }
            }
        }
    }
    let mut guards = 0;
    let mut seed = 0x319af174u64;
    for n in [1, 2, 3, 7, 16, 17, 31, 32, 33, 255, 256, 1024, 8192] {
        for mode in 0..4 {
            let mut col = Vec::new();
            for i in 0..n {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                col.push(match mode {
                    0 => 0,
                    1 => (i % 3) as u8,
                    2 => ((i / 7) % 2) as u8,
                    _ => seed as u8,
                });
            }
            for p in [0, n / 2, n - 1] {
                kernel::check(&col, p as u32).unwrap();
                guards += 1;
            }
        }
    }
    println!("exhaustive_cases={cases} deterministic_cases={guards} arms=3 exact=true root_equal=true allocation_equal=true invalid_rejected=2");
}
