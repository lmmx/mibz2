// This file goes in trace::tests in a third, test-only tree.
#[test]
fn forward_retained_after_refusal() {
    let mut scan = Scanner::new(SliceSource(include_bytes!("../mixed.bz2")));
    let reference = include_bytes!("../mixed.out");
    let k = Kernels::detect();
    let mut state = Scratch::<crate::bwt::Segmented>::default();
    let mut at = 0;
    let mut out = Vec::new();
    let mut syms = Vec::new();
    for (i, strong) in [true, false, true, false, false, true, false, true]
        .into_iter()
        .enumerate()
    {
        let Event::Block { symbols, .. } = scan.next(syms).unwrap() else {
            panic!("missing block {i}");
        };
        out.clear();
        decode_block(&symbols, k, &mut state, &mut out).unwrap();
        assert!(out == reference[at..at + out.len()]);
        at += out.len();
        let history = state.allocation_history();
        let x = history.last().unwrap();
        assert_eq!(x.route, OutputRoute::Runs);
        assert_eq!(x.used_forward, strong);
        let errors = validate_worker(history, &state.buffers(), true);
        assert!(errors.is_empty(), "{errors:?}");
        let cap = |name| get(&x.buffers, name).cap;
        let arena = cap("forward.workspace");
        let tt = cap("tt");
        assert_eq!(arena, 2_380_158);
        if i == 0 {
            assert_eq!(tt, 0);
        } else {
            assert!(tt >= 4 * 899_948);
        }
        println!(
            "mixed {i} {} {strong} {arena} {tt} {} {} {}",
            x.rows,
            arena + tt,
            cap("seg.bufs"),
            cap("ll")
        );
        syms = symbols.syms;
    }
    assert_eq!(at, reference.len());
    assert!(matches!(scan.next(syms).unwrap(), Event::Done));
}
