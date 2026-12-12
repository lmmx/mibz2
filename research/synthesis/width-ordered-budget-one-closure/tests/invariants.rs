use width_ordered_budget_one_closure::dense_oracle::{find_minimal_k2_counterexample, DenseBwt};
use width_ordered_budget_one_closure::evaluator::CoreEvaluator;
use width_ordered_budget_one_closure::frozen_ref::{
    woc_vertices_sorted, FrozenInitial, FrozenNetwork,
};
use width_ordered_budget_one_closure::{
    bytes_to_runs, run_woc1, run_woc1_scratch, RefinedColumn, WocScratch,
};

#[test]
fn exhaustive_binary_through_n9_matches_frozen_and_dense() {
    let mut sc = WocScratch::default();
    for n in 1usize..=9 {
        for mask in 0usize..(1usize << n) {
            let mut l = vec![0u8; n];
            for (i, slot) in l.iter_mut().enumerate() {
                *slot = ((mask >> i) & 1) as u8;
            }
            let d = DenseBwt::new(&l, 0);
            let runs = bytes_to_runs(&l);
            for p in 0..n {
                let col = RefinedColumn::from_runs(&runs, n as u32, p as u32);
                let woc = run_woc1(&col, 1);
                let finit = FrozenInitial::from_refined(&col);
                let mut fnet = FrozenNetwork::new(&finit);
                fnet.first();

                assert_eq!(woc.closed_cycle, fnet.closed);
                if !d.is_primitive() {
                    if !woc.closed_cycle {
                        assert_eq!(woc_vertices_sorted(&woc.core), fnet.live_vertices_sorted());
                    }
                    continue;
                }
                assert!(!woc.closed_cycle);
                assert_eq!(woc_vertices_sorted(&woc.core), fnet.live_vertices_sorted());
                assert_eq!(woc.metrics.smooth, fnet.b.joined);
                assert_eq!(woc.metrics.total_cuts, fnet.b.paths);

                let dp = DenseBwt::new(&l, p);
                dp.verify_core(&woc.core, &woc.book, true);

                // Verify streaming WocScratch matches exact core vertex set and counts.
                let pt = run_woc1_scratch(&runs, n as u32, p as u32, 1, &mut sc, false);
                assert_eq!(pt.vertices, woc.metrics.vertices);
                assert_eq!(pt.smooth, woc.metrics.smooth);
                assert_eq!(pt.cuts, woc.metrics.total_cuts);
                assert_eq!(
                    woc_vertices_sorted(&sc.core),
                    woc_vertices_sorted(&woc.core)
                );

                // Verify direct CoreEvaluator reproduces forward bytes.
                let ev = CoreEvaluator::build(&col, &woc.core);
                let mut out = Vec::new();
                ev.evaluate_flat_words(&woc.book, &mut out);
                assert_eq!(out, dp.decode_forward());
            }
        }
    }
}

#[test]
fn minimal_k2_non_monotonicity_counterexample_n7() {
    let cex = find_minimal_k2_counterexample().expect("must find K=2 witness");
    assert_eq!(cex.l.len(), 7);
    assert_eq!(cex.l, vec![1, 1, 1, 0, 0, 0, 0]);
    assert_eq!(cex.p, 4);
    assert_eq!(cex.narrow_vertex, (4, 4, 3));
    assert_eq!(cex.wider_vertex, (0, 0, 4));
    assert!(cex.wider_vertex.2 > cex.narrow_vertex.2);
}

#[test]
fn truncated_woc1_is_exact_and_matches_scratch() {
    let l: Vec<u8> = b"abracadabra!abracadabra".to_vec();
    let runs = bytes_to_runs(&l);
    let d = DenseBwt::new(&l, 0);
    // Find a valid primitive BWT via rotation-like column.
    let mut prim_l = vec![1, 0, 1, 1, 0, 0, 1, 0, 0, 1, 1];
    let p = 0;
    while !DenseBwt::new(&prim_l, p).is_primitive() {
        prim_l.push(0);
    }
    let _ = (runs, d);
    let runs = bytes_to_runs(&prim_l);
    let col = RefinedColumn::from_runs(&runs, prim_l.len() as u32, p as u32);
    let dp = DenseBwt::new(&prim_l, p);
    let mut sc = WocScratch::default();
    for &wmin in &[1u32, 2, 4] {
        let woc = run_woc1(&col, wmin);
        assert!(!woc.closed_cycle);
        dp.verify_core(&woc.core, &woc.book, wmin == 1);
        let pt = run_woc1_scratch(&runs, prim_l.len() as u32, p as u32, wmin, &mut sc, false);
        assert_eq!(pt.vertices, woc.metrics.vertices);
        assert_eq!(pt.smooth, woc.metrics.smooth);
        assert_eq!(pt.cuts, woc.metrics.total_cuts);
        assert_eq!(
            woc_vertices_sorted(&sc.core),
            woc_vertices_sorted(&woc.core)
        );
    }
}
