pub fn serial(data: &[u8], want: &[u8], round: usize) {
    let bits = candidates(data, 1).unwrap();
    let mut ctx = Decode::new(data, &bits, 1).unwrap();
    let mut buf = Buffer::default();
    let mut dst = vec![0u8; want.len()];
    let mut at = 0;
    for (i, &bit) in bits.iter().enumerate() {
        crate::STATS.with(|s| s.set([0; 32]));
        let t = std::time::Instant::now();
        crate::START.with(|s| s.set(t));
        let p = ctx.decoders[0]
            .plan(data, bit, ctx.levels[i], &mut buf, ctx.k)
            .unwrap();
        let u = std::time::Instant::now();
        let end = at + p.len;
        let sum = buf.finish(&mut dst[at..end], ctx.k).unwrap();
        let finish = u.elapsed().as_nanos();
        assert_eq!(sum, p.crc);
        assert!(dst[at..end] == want[at..end], "block {i}");
        let stats = crate::STATS.with(std::cell::Cell::get);
        print!("{round},{i}");
        for x in stats {
            print!(",{x}");
        }
        println!(",{},{finish},{}", (u - t).as_nanos(), p.len);
        at = end;
    }
    assert_eq!(at, want.len());
}
