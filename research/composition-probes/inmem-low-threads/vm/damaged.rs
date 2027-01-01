use std::io::Read;
/// Damaged real blocks: bytes and error against 0.5.42's `decode_parallel`/stream reader
#[test]
fn damaged_large_blocks_agree() {
    let f = std::env::var("FUZZ").unwrap();
    let seed: u64 = std::env::var("SEED").unwrap().parse().unwrap();
    let d = std::fs::read(&f).unwrap();
    let t0 = std::time::Instant::now();
    let (mut s, mut n, mut errs) = (seed.wrapping_mul(0x9e3779b97f4a7c15) | 1, 0, 0);
    while t0.elapsed().as_secs() < 40 {
        let mut r = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let mut b = d.clone();
        match r() % 4 {
            0 => {
                let c = (r() as usize) % b.len();
                b.truncate(c)
            }
            1 => {
                for _ in 0..1 + r() % 3 {
                    let p = (r() as usize) % b.len();
                    b[p] ^= 1 << (r() % 8)
                }
            }
            // near a block's head: header, maps, tables
            2 => {
                let p = 4 + (r() as usize) % 120;
                b[p] ^= 1 << (r() % 8)
            }
            // a false magic in the middle of the data
            _ => {
                let p = (r() as usize) % (b.len() - 6);
                b[p..p + 6].copy_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59])
            }
        }
        let run = |mut x: Box<dyn Read>| {
            let mut o = vec![];
            let e = x.read_to_end(&mut o).map_err(|e| e.to_string());
            (o, e)
        };
        let want = run(Box::new(mibz2::BzReader::parallel(
            std::io::Cursor::new(b.clone()),
            2,
        )));
        let got = run(Box::new(mibz2::BzReader::parallel_in_memory_as(
            b,
            2,
            Some(2),
        )));
        assert!(
            want.1 == got.1 && want.0 == got.0,
            "case {n} seed {seed}: {:?} {:?} {} {}",
            want.1,
            got.1,
            want.0.len(),
            got.0.len()
        );
        n += 1;
        errs += want.1.is_err() as u32;
    }
    println!("FUZZ {f} seed {seed}: {n} cases agree, {errs} with an error");
}
