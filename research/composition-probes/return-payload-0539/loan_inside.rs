pub(crate) fn inspect_loans(data: &[u8], want: &[u8]) {
    let bits = candidates(data, 1).unwrap();
    assert_eq!(bits.len(), 210);
    let enough = frames_for(1, bits.len());
    println!("step frames blocks retired rereads r_pending codes raw");
    for (step, nframes) in [
        (0, enough),
        (1, enough),
        (2, enough),
        (3, enough),
        (4, enough),
        (5, enough),
        (0, 0),
        (0, 1),
        (0, 150),
        (0, 696),
    ] {
        let mut slab = frames::Slab::new(nframes);
        let mut ctx = Decode::new(data, &bits, 1, slab.frames()).unwrap();
        let mut buf = Buffer::default();
        let mut lengths = [0usize; 3];
        let mut at = 0usize;
        crate::TAKEN.with(|s| s.set(0));
        crate::REFRESH.with(|s| s.set(0));
        for (idx, &bit) in bits.iter().enumerate() {
            let start = at;
            // First exercise the requested path, then the same worker
            // naturally continuing with the actual refusal flag.
            ctx.shelf.refused.store(step == 5, Relaxed);
            for j in 0..2 {
                crate::STEP.with(|s| s.set(if j == 0 { step } else { 0 }));
                let d = &mut ctx.decoders[0];
                let p = d
                    .plan(data, bit, ctx.levels[idx], &mut buf, ctx.k, &ctx.shelf)
                    .unwrap();
                let mut dst = vec![0x5a; p.len];
                let crc = buf.finish(&mut dst, ctx.k);
                let coded = buf.program.as_ref().is_some_and(|x| x.len > 0);
                lengths[if !buf.tape.is_empty() {
                    0
                } else if coded {
                    1
                } else {
                    2
                }] += 1;
                assert_eq!(crc, Some(p.crc));
                assert!(
                    dst == want[start..start + p.len],
                    "bad job at index {idx}, pass {j}, step {step}"
                );
                assert!(d.bank.capacity() == 0 && d.scratch.inverse.links().capacity() == 0);
                if j == 0 {
                    at += p.len;
                } else {
                    assert_eq!(start + p.len, at)
                }
                ctx.shelf.frames.dead(&mut buf.tape);
            }
        }
        assert_eq!(at, want.len());
        let retired = crate::TAKEN.with(std::cell::Cell::get);
        let rereads = crate::REFRESH.with(std::cell::Cell::get);
        println!(
            "{step} {nframes} {} {retired} {rereads} {} {} {}",
            bits.len() * 2,
            lengths[0],
            lengths[1],
            lengths[2]
        );
        if nframes == enough {
            let expected = match step {
                1..=3 => (117, 117),
                4 | 5 => (0, 0),
                _ => (234, 0),
            };
            assert_eq!((retired, rereads), expected);
        }
        if nframes == 0 {
            assert_eq!(retired, 0);
        }
    }
}
