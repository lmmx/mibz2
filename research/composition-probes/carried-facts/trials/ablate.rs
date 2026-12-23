//! R1, training only. Included after the panel has parsed all 431 indices.
thread_local! {static LEVEL:Cell<usize>=const {Cell::new(0)};}
pub(crate) fn level() -> usize {
    LEVEL.get()
}

fn train(mut blocks: Vec<Input>, reference: &[u8], k: Kernels) {
    blocks.retain(|b| b.group == 0);
    assert_eq!(blocks.len(), 117);
    let mut arms: [Arm; 4] = std::array::from_fn(|_| Arm::default());
    for input in &mut blocks {
        for a in [0, 1, 0, 2, 0, 3] {
            LEVEL.set(a);
            SELECT.set(a != 0);
            APPLIED.set(0);
            FINISHED.set(0);
            BILL.set([0; 4]);
            let t = arms[a].decode(input, k);
            assert_eq!((APPLIED.get(), FINISHED.get()), (1, 1));
            assert!(arms[a].out == reference[input.extent.clone()]);
            assert!(t[0] > 0 && t[1] > 0);
            if a != 0 {
                let mut expected = input.expected;
                if a == 1 {
                    expected[2] = 0;
                }
                assert_eq!(&BILL.get()[..3], &expected);
            }
        }
        assert!(GRAPH.take().is_none());
    }
    CHECK.set(false);
    eprintln!("All four arms verified on the 117 training blocks. No other workers timed.");
    println!("round\tarm\tproduce_ns\tconsume_ns");
    for r in 0..8 {
        for j in 0..4 {
            let a = (r % 4 + if r < 4 { j } else { 3 - j }) % 4;
            LEVEL.set(a);
            SELECT.set(a != 0);
            APPLIED.set(0);
            FINISHED.set(0);
            let (mut s, mut c) = (0, 0);
            for input in &mut blocks {
                let t = arms[a].decode(input, k);
                s += t[0];
                c += t[1];
            }
            assert_eq!((APPLIED.get(), FINISHED.get()), (117, 117));
            println!("{r}\t{a}\t{s}\t{c}");
        }
    }
}
