// Included in panel.rs. Avoid the census assumption that split implies
// successful page setup. Keep separate recycled workers for the two arms.
fn refusal(compressed: &[u8], reference: &[u8]) {
    let k = Kernels::detect();
    let mut scan = stream::Scanner::new(stream::SliceSource(compressed));
    let mut arms = [Arm::default(), Arm::default()];
    let (mut at, mut num) = (0, 0);
    while let stream::CompactEvent::Block { index, symbols, .. } =
        scan.next_compact(block::SymBuf::default()).unwrap()
    {
        assert_eq!(index as usize, num);
        // At least 98 pages of 512 bytes are required. The short cases
        // all have fewer than 49,000 raw bytes even after RLE1.
        let fits = num % 2 == 1;
        let end = at + if fits { 82_573 } else { 48_000 };
        let mut input = Input {
            symbols,
            extent: at..end,
            group: 0,
            expected: [0; 3],
        };
        for (a, arm) in arms.iter_mut().enumerate() {
            SELECT.set(a == 1);
            APPLIED.set(0);
            FINISHED.set(0);
            BILL.set([0; 4]);
            arm.decode(&mut input, k);
            assert_eq!(APPLIED.get(), 1);
            assert_eq!(FINISHED.get(), usize::from(fits));
            assert!(!crate::interior::active());
            assert!(arm.out == reference[at..end]);
            if a == 1 {
                assert!(BILL.get()[0] > 0);
            }
            crate::interior::verify_recovery(fits && a == 1);
        }
        assert!(GRAPH.take().is_none());
        at = end;
        num += 1;
    }
    assert_eq!((at, num), (reference.len(), 12));
    println!("6 page refusals and 6 fused reuses per arm, graphs, bytes and CRCs exact");
}
