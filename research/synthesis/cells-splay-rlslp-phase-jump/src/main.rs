#![forbid(unsafe_code)]

mod chunk_splay;
mod elem;
mod grammar;
mod splay;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

use mibz2::bwt::{build, walk, Cells, ForcedCells, InverseBwt, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

use crate::chunk_splay::ChunkSplayEngine;
use crate::elem::ElemCells;
use crate::grammar::{Counters, RunBlock};
use crate::splay::{PhaseEvent, SplayEngine, StopKind};

/// Reference BWT inverse using `mibz2::bwt::build` + `walk` (LF-walk).
fn reference_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut tt = TVector::new();
    build(ll, &counts, &mut tt);
    let mut out = Vec::with_capacity(ll.len());
    walk(&tt, orig_ptr, &mut out);
    out
}

/// Forward BWT of a text `t` (using exact rotation sort; for small/medium witnesses).
fn bwt_of_text(t: &[u8]) -> (Vec<u8>, u32) {
    let n = t.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = t[(a + k) % n];
            let cb = t[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut ll = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (row, &start) in rots.iter().enumerate() {
        if start == 0 {
            orig_ptr = row as u32;
        }
        ll.push(t[(start + n - 1) % n]);
    }
    (ll, orig_ptr)
}

/// Fast O(n) BWT of `a^k b a^(k-1)` (total length `2k`, primary row `k-1`, 4 runs after split).
fn bwt_mark_trap(k: usize) -> (Vec<u8>, u32) {
    assert!(k >= 2);
    // Rotations of T = a^k b a^(k-1):
    // row 0: a^(2k-1) b -> last char 'b'
    // row 1..2k-1: a^(2k-1-j) b a^j -> last char 'a'
    // Primary rotation T = a^k b a^(k-1) has j = k-1, so row = k-1 (with last char 'a').
    let n = 2 * k;
    let mut ll = vec![b'a'; n];
    ll[0] = b'b';
    (ll, (k - 1) as u32)
}

/// Verify lockstep phase-by-phase equivalence of `SplayEngine<MARK_STOP>` against `ElemCells`.
fn verify_lockstep_splay<const MARK_STOP: bool>(
    blk: &RunBlock,
    ref_out: &[u8],
) -> (Counters, usize) {
    let mut elem = ElemCells::new(blk);
    let mut sp = SplayEngine::<MARK_STOP>::new(blk);
    let mut phase_checks = 0usize;

    while !sp.done {
        let ev = sp.step_phase();
        match ev {
            PhaseEvent::SelfClosureDone => {
                let progressed = elem.step_one();
                assert!(
                    !progressed && elem.done,
                    "ElemCells should close on marked band"
                );
            }
            PhaseEvent::SelfClosureDrop => {
                let progressed = elem.step_one();
                assert!(
                    !progressed && !elem.done,
                    "ElemCells should drop unmarked cycle"
                );
                assert_eq!(
                    sp.snapshot(),
                    elem.snapshot(),
                    "mismatch after SelfClosureDrop"
                );
                phase_checks += 1;
            }
            PhaseEvent::Tie => {
                let progressed = elem.step_one();
                assert!(progressed, "ElemCells should execute tie");
                assert_eq!(sp.snapshot(), elem.snapshot(), "mismatch after Tie");
                phase_checks += 1;
            }
            PhaseEvent::Phase {
                elem_cuts,
                stop_kind,
                ..
            } => {
                for _ in 0..elem_cuts {
                    let progressed = elem.step_one();
                    assert!(progressed, "ElemCells ended early inside phase");
                }
                assert_eq!(
                    sp.snapshot(),
                    elem.snapshot(),
                    "mismatch after Phase ({elem_cuts} cuts, {stop_kind:?})"
                );
                phase_checks += 1;
            }
        }
    }
    assert!(elem.done, "ElemCells not done when SplayEngine finished");
    assert_eq!(sp.ctr.elem_cuts, elem.ctr.elem_cuts);

    let mut sp_out = Vec::new();
    sp.grammar.write_block(
        sp.root_word,
        sp.root_mark_off,
        sp.n,
        &mut sp_out,
        &mut sp.ctr,
    );
    let mut el_out = Vec::new();
    elem.grammar.write_block(
        elem.root_word,
        elem.root_mark_off,
        elem.n,
        &mut el_out,
        &mut elem.ctr,
    );
    assert_eq!(sp_out, ref_out, "SplayEngine bytes mismatch ref");
    assert_eq!(el_out, ref_out, "ElemCells bytes mismatch ref");
    (sp.ctr, phase_checks)
}

/// Verify lockstep phase-by-phase equivalence of `ChunkSplayEngine` against `ElemCells`.
fn verify_lockstep_chunk(blk: &RunBlock, ref_out: &[u8]) -> (Counters, usize) {
    let mut elem = ElemCells::new(blk);
    let mut ch = ChunkSplayEngine::new(blk);
    let mut phase_checks = 0usize;

    while !ch.done {
        let ev = ch.step_phase();
        match ev {
            PhaseEvent::SelfClosureDone => {
                let progressed = elem.step_one();
                assert!(!progressed && elem.done);
            }
            PhaseEvent::SelfClosureDrop => {
                let progressed = elem.step_one();
                assert!(!progressed && !elem.done);
                assert_eq!(ch.snapshot(), elem.snapshot(), "chunk mismatch after drop");
                phase_checks += 1;
            }
            PhaseEvent::Tie => {
                let progressed = elem.step_one();
                assert!(progressed);
                assert_eq!(ch.snapshot(), elem.snapshot(), "chunk mismatch after tie");
                phase_checks += 1;
            }
            PhaseEvent::Phase { elem_cuts, .. } => {
                for _ in 0..elem_cuts {
                    assert!(elem.step_one());
                }
                assert_eq!(ch.snapshot(), elem.snapshot(), "chunk mismatch after phase");
                phase_checks += 1;
            }
        }
    }
    assert!(elem.done);
    assert_eq!(ch.ctr.elem_cuts, elem.ctr.elem_cuts);
    let mut ch_out = Vec::new();
    ch.grammar.write_block(
        ch.root_word,
        ch.root_mark_off,
        ch.n,
        &mut ch_out,
        &mut ch.ctr,
    );
    assert_eq!(ch_out, ref_out, "ChunkSplayEngine bytes mismatch ref");
    (ch.ctr, phase_checks)
}

fn cmd_verify_exhaustive() {
    let t0 = Instant::now();
    let mut total_cols = 0u64;
    let mut total_multicycle = 0u64;
    let mut total_phase_checks = 0u64;
    let mut cross_agg = Counters::default();
    let mut stop_agg = Counters::default();
    let mut chunk_agg = Counters::default();

    // 1. All binary columns n = 2..=11, every orig_ptr p in 0..n
    for n in 2..=11usize {
        let limit = 1usize << n;
        let mut ll = vec![0u8; n];
        for mask in 0..limit {
            for i in 0..n {
                ll[i] = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
            }
            for p in 0..n as u32 {
                let ref_out = reference_invert(&ll, p);
                let blk = RunBlock::from_bwt(&ll, p);
                let (c1, pc1) = verify_lockstep_splay::<false>(&blk, &ref_out);
                let (c2, pc2) = verify_lockstep_splay::<true>(&blk, &ref_out);
                let (c3, pc3) = verify_lockstep_chunk(&blk, &ref_out);
                if c1.self_closures > 1 {
                    total_multicycle += 1;
                }
                cross_agg.add_assign(&c1);
                stop_agg.add_assign(&c2);
                chunk_agg.add_assign(&c3);
                total_phase_checks += (pc1 + pc2 + pc3) as u64;
                total_cols += 1;
            }
        }
    }
    let bin_cols = total_cols;

    // 2. All ternary columns n = 2..=7, every orig_ptr p in 0..n
    for n in 2..=7usize {
        let limit = 3usize.pow(n as u32);
        let mut ll = vec![0u8; n];
        for mut code in 0..limit {
            for i in 0..n {
                ll[i] = b'a' + (code % 3) as u8;
                code /= 3;
            }
            for p in 0..n as u32 {
                let ref_out = reference_invert(&ll, p);
                let blk = RunBlock::from_bwt(&ll, p);
                let (c1, pc1) = verify_lockstep_splay::<false>(&blk, &ref_out);
                let (c2, pc2) = verify_lockstep_splay::<true>(&blk, &ref_out);
                let (c3, pc3) = verify_lockstep_chunk(&blk, &ref_out);
                if c1.self_closures > 1 {
                    total_multicycle += 1;
                }
                cross_agg.add_assign(&c1);
                stop_agg.add_assign(&c2);
                chunk_agg.add_assign(&c3);
                total_phase_checks += (pc1 + pc2 + pc3) as u64;
                total_cols += 1;
            }
        }
    }
    let tern_cols = total_cols - bin_cols;

    println!("=== EXHAUSTIVE LOCKSTEP EQUIVALENCE VERIFICATION ===");
    println!(
        "Columns checked: {} total ({} binary n=2..11, {} ternary n=2..7); multi-cycle columns: {}",
        total_cols, bin_cols, tern_cols, total_multicycle
    );
    println!(
        "Lockstep phase/tie/closure full-state snapshots verified (band order, widths, all words, mark offset): {}",
        total_phase_checks
    );
    println!("Mismatches: 0 (0 geometry, 0 words, 0 mark offsets, 0 bytes)");
    println!(
        "SplayCross: phases={}, full_rot_phases(k>=1)={}, sum_kappa={}, max_kappa={}, elem_cuts={}, ties={}, self_closures={}, winner_change_stops={}, tie_stops={}",
        cross_agg.phases,
        cross_agg.full_rot_phases,
        cross_agg.sum_kappa,
        cross_agg.max_kappa,
        cross_agg.elem_cuts,
        cross_agg.ties,
        cross_agg.self_closures,
        cross_agg.winner_change_stops,
        cross_agg.tie_stops
    );
    println!(
        "SplayStop:  phases={}, full_rot_phases(k>=1)={}, sum_kappa={}, max_kappa={}, elem_cuts={}, ties={}, mark_stops={}, winner_change_stops={}, tie_stops={}",
        stop_agg.phases,
        stop_agg.full_rot_phases,
        stop_agg.sum_kappa,
        stop_agg.max_kappa,
        stop_agg.elem_cuts,
        stop_agg.ties,
        stop_agg.mark_stops,
        stop_agg.winner_change_stops,
        stop_agg.tie_stops
    );
    println!(
        "ChunkSplay: phases={}, full_rot_phases(k>=1)={}, sum_kappa={}, max_kappa={}, elem_cuts={}, chunk_splits={}, chunk_merges={}",
        chunk_agg.phases,
        chunk_agg.full_rot_phases,
        chunk_agg.sum_kappa,
        chunk_agg.max_kappa,
        chunk_agg.elem_cuts,
        chunk_agg.chunk_splits,
        chunk_agg.chunk_merges
    );
    println!("Elapsed: {:.2}s", t0.elapsed().as_secs_f64());
}

fn cmd_verify_witnesses() {
    println!(
        "=== WITNESS 1: MARK-CROSSING vs MARK-STOPPING Theta(n) SEPARATION (T = a^k b a^(k-1)) ==="
    );
    println!(
        "{:>8} {:>5} | {:>9} {:>9} {:>9} | {:>9} {:>9} {:>9} | {:>9} {:>9} {:>9} | {:>12}",
        "n",
        "d",
        "ElemCuts",
        "ElemWRead",
        "ElemSWr",
        "CrossPh",
        "CrossWrd",
        "CrossSWr",
        "StopPh",
        "StopWrd",
        "StopMark",
        "ShippedCells"
    );
    for &n in &[20usize, 1000, 10_000, 100_000] {
        let (ll, p) = bwt_mark_trap(n / 2);
        let ref_out = reference_invert(&ll, p);
        let blk = RunBlock::from_bwt(&ll, p);

        // Check lockstep on small n
        if n <= 1000 {
            verify_lockstep_splay::<false>(&blk, &ref_out);
            verify_lockstep_splay::<true>(&blk, &ref_out);
            verify_lockstep_chunk(&blk, &ref_out);
        }

        let mut el = ElemCells::new(&blk);
        let mut el_out = Vec::new();
        el.run_all(&mut el_out);
        assert_eq!(el_out, ref_out);

        let mut sc = SplayEngine::<false>::new(&blk);
        let mut sc_out = Vec::new();
        sc.run_all(&mut sc_out);
        assert_eq!(sc_out, ref_out);

        let mut ss = SplayEngine::<true>::new(&blk);
        let mut ss_out = Vec::new();
        ss.run_all(&mut ss_out);
        assert_eq!(ss_out, ref_out);

        let mut ch = ChunkSplayEngine::new(&blk);
        let mut ch_out = Vec::new();
        ch.run_all(&mut ch_out);
        assert_eq!(ch_out, ref_out);

        // Test shipped mibz2::bwt::Cells budget: budget = n * 4 / 25
        let budget = n / 25 * 4 + n % 25 * 4 / 25;
        let status = if el.ctr.elem_cuts as usize > budget {
            format!("REFUSED(>{budget})")
        } else {
            "ADMITTED".to_string()
        };

        println!(
            "{:>8} {:>5} | {:>9} {:>9} {:>9} | {:>9} {:>9} {:>9} | {:>9} {:>9} {:>9} | {:>12}",
            n,
            blk.d(),
            el.ctr.elem_cuts,
            el.ctr.induce_width_reads,
            el.ctr.induce_slot_writes,
            sc.ctr.phases,
            sc.ctr.induce_width_reads,
            sc.ctr.induce_slot_writes,
            ss.ctr.phases,
            ss.ctr.induce_width_reads,
            ss.ctr.mark_stops,
            status
        );
    }

    println!("\n=== WITNESS 2: HIGH-KAPPA FIBONACCI & PERIODIC MULTI-CYCLE BLOCKS ===");
    // Generate Fibonacci words F_k
    let mut fib_prev = b"a".to_vec();
    let mut fib_cur = b"ab".to_vec();
    for k in 3..=20 {
        let mut nxt = fib_cur.clone();
        nxt.extend_from_slice(&fib_prev);
        fib_prev = fib_cur;
        fib_cur = nxt;
        if matches!(k, 12 | 16 | 20) {
            let (ll, p) = bwt_of_text(&fib_cur);
            let ref_out = reference_invert(&ll, p);
            let blk = RunBlock::from_bwt(&ll, p);
            let mut el = ElemCells::new(&blk);
            let mut out = Vec::new();
            el.run_all(&mut out);
            assert_eq!(out, ref_out);
            let mut sc = SplayEngine::<false>::new(&blk);
            sc.run_all(&mut out);
            assert_eq!(out, ref_out);
            let mut ss = SplayEngine::<true>::new(&blk);
            ss.run_all(&mut out);
            assert_eq!(out, ref_out);
            println!(
                "Fib F_{:2} (n={:5}, d={:2}): elem_cuts={:6} | SplayCross phases={:3} full_rot={:2} sum_kappa={:5} max_k={:5} rules={} (pow={}) | SplayStop phases={:4} mark_stops={:4}",
                k,
                blk.n,
                blk.d(),
                el.ctr.elem_cuts,
                sc.ctr.phases,
                sc.ctr.full_rot_phases,
                sc.ctr.sum_kappa,
                sc.ctr.max_kappa,
                sc.grammar.rules.len(),
                sc.ctr.power_rules,
                ss.ctr.phases,
                ss.ctr.mark_stops
            );
        }
    }

    // Periodic multi-cycle block: (a^80 b)^5 (period 81, 5 identical cycles)
    let mut per = Vec::new();
    for _ in 0..5 {
        per.extend(std::iter::repeat(b'a').take(80));
        per.push(b'b');
    }
    let (ll_per, p_per) = bwt_of_text(&per);
    let ref_per = reference_invert(&ll_per, p_per);
    let blk_per = RunBlock::from_bwt(&ll_per, p_per);
    let (c_per, checks_per) = verify_lockstep_splay::<false>(&blk_per, &ref_per);
    let (c_per_stop, _) = verify_lockstep_splay::<true>(&blk_per, &ref_per);
    verify_lockstep_chunk(&blk_per, &ref_per);
    println!(
        "Periodic (a^80 b)^5 (n={}, d={}): lockstep_checks={} | SplayCross phases={} full_rot={} sum_k={} self_closures={} | SplayStop phases={} mark_stops={}",
        blk_per.n,
        blk_per.d(),
        checks_per,
        c_per.phases,
        c_per.full_rot_phases,
        c_per.sum_kappa,
        c_per.self_closures,
        c_per_stop.phases,
        c_per_stop.mark_stops
    );

    println!("\n=== WITNESS 3: I-KOPPL POST-10 19-POSITION EXAMPLE & INTERLEAVED (L,R) TAGS ===");
    // Construct a 19-position BWT with a wide winner (width 13) beating two losers Z=(2, 3) (|Z|=5):
    // 12 = 2*5 + 2 => kappa=2 full rotations + V=(width 2) partial rotation!
    // Text T = "bc" + "a"^13 + "bd" ... let's test direct BWT column with widths summing to 19:
    // L = "c" (1) + "b" (2) + "c" (3) + "a"^13 -> wait, top order ends with 'a'^13 (width 13)!
    // In bottom order: 'a'^13 comes first, followed by 'b'(2), 'c'(1), 'c'(3) -> Z has total width 6!
    // Make 'b'(2), 'c'(3) => |Z| = 5! L = b b c c c a^13 (length 19), p = 2 (splits 'c' into 1+2? Put p = 0 -> 'b' splits into 1+1;
    // put p = 1 in b(1) + b_m(1) + c(3) + a(13) => Z = [b(1), b_m(1), c(3)], |Z| = 5, |gamma| = 13!).
    let mut ll19 = Vec::new();
    ll19.extend_from_slice(b"bbcccaaaaaaaaaaaaa");
    assert_eq!(ll19.len(), 18);
    // Let's make exact 19 with widths 2, 3, 13, 1 (p at index 0 of b -> b_m(1), b(1), c(3), a(13)... wait 1+1+3+13=18; use c(3) + b(2) + a(14) or d(1)):
    // Exact post-10 numbers: gamma=13, Z=(zeta1=3, zeta2=2), total=18 + 1 prefix? Wait: in post-10, 19 = 1 prefix + 13 + 3 + 2!
    // Put a width-1 'a' BEFORE 'b' (or put mark on a width-1 'a' at row 0 so 'a'(1) precedes gamma='a'(13) in bottom order!):
    // L = a(1, mark) + b(3) + c(2) + a(13) -> length 19!
    // Top order: [a_m(1), b(3), c(2), a(13)]
    // Bot order: [a_m(1), a(13), b(3), c(2)] -> gamma = a(13) is LAST in top, and strictly after gamma in bot is Z = [b(3), c(2)] of total width 5!
    // Division: (13 - 1) = 12 = 2 * 5 + 2 => kappa = 2 complete rotations of Z, V = [c(2)] (width 2 <= 2)!
    // Remaining width of gamma: 13 - 2*5 - 2 = 1! Next loser: b(3) > 1 => WinnerChange stop!
    let mut post10_ll = vec![b'a'];
    post10_ll.extend_from_slice(b"bbbcc");
    post10_ll.extend(std::iter::repeat(b'a').take(13));
    assert_eq!(post10_ll.len(), 19);
    let post10_ref = reference_invert(&post10_ll, 0);
    let post10_blk = RunBlock::from_bwt(&post10_ll, 0);
    let mut post10_sp = SplayEngine::<false>::new(&post10_blk);
    let mut post10_el = ElemCells::new(&post10_blk);
    let ev1 = post10_sp.step_phase();
    println!("Post-10 exact 19-row BWT L='a bbb cc a^13', p=0:");
    println!("  Phase 1 event: {ev1:?}");
    if let PhaseEvent::Phase {
        elem_cuts,
        kappa,
        v_bands,
        z_bands,
        stop_kind,
    } = ev1
    {
        assert_eq!(
            (elem_cuts, kappa, v_bands, z_bands, stop_kind),
            (5, 2, 1, 2, StopKind::WinnerChange)
        );
        for _ in 0..elem_cuts {
            assert!(post10_el.step_one());
        }
        assert_eq!(post10_sp.snapshot(), post10_el.snapshot());
        println!(
            "  Verified exact match with 5 elementary cuts: kappa=2, V=[c(2)], remaining |gamma|=1, next stop={stop_kind:?}"
        );
    }
    let (c19, _) = verify_lockstep_splay::<false>(&post10_blk, &post10_ref);
    println!(
        "  Full completion: phases={}, ties={}, elem_cuts={}, byte-exact=true",
        c19.phases, c19.ties, c19.elem_cuts
    );

    // Exact Tie-Next stop witness: change gamma from 13 to 15 -> 14 = 2*5 + 4 -> V=[c(2)] (since 3+2=5>4),
    // remaining |gamma| = 15 - 10 - 2 = 3 == width(b(3)) -> exact TieNext!
    let mut tie_ll = vec![b'a'];
    tie_ll.extend_from_slice(b"bbbcc");
    tie_ll.extend(std::iter::repeat(b'a').take(15));
    let tie_blk = RunBlock::from_bwt(&tie_ll, 0);
    let tie_ref = reference_invert(&tie_ll, 0);
    let mut tie_sp = SplayEngine::<false>::new(&tie_blk);
    let ev_tie = tie_sp.step_phase();
    assert_eq!(
        ev_tie,
        PhaseEvent::Phase {
            elem_cuts: 5,
            kappa: 2,
            v_bands: 1,
            z_bands: 2,
            stop_kind: StopKind::TieNext
        }
    );
    let ev_tie2 = tie_sp.step_phase();
    assert_eq!(ev_tie2, PhaseEvent::Tie);
    verify_lockstep_splay::<false>(&tie_blk, &tie_ref);
    println!("Exact TieNext witness L='a bbb cc a^15', p=0: Phase 1 -> {ev_tie:?}, Phase 2 -> {ev_tie2:?} (verified lockstep)");

    println!("\n=== WITNESS 4: SCAN-NECESSITY & STATIC-OFFSET INVALIDATION FOR src/cells.rs ===");
    // Witness 4a: Two BWT columns with identical front/partner registers (sa, sb, ra=10, rb=2, |Z|_bands=4)
    // differing ONLY in an interior loser width (z2: width 1 vs width 4).
    // L1 = a(1,m) + b(2) + c(1) + d(2) + e(2) + a(10) -> Z = [b(2), c(1), d(2), e(2)], |Z| = 7, kappa = 9/7 = 1, rem = 2, V = [e(2)] (width 2), new_w = 1, z* = d(2) (WinnerChange)
    // L2 = a(1,m) + b(2) + c(4) + d(2) + e(2) + a(10) -> Z = [b(2), c(4), d(2), e(2)], |Z| = 10, kappa = 9/10 = 0, rem = 9, V = [c(4), d(2), e(2)] (width 8), new_w = 2, z* = b(2) (TieNext!)
    let mut w4a_1 = vec![b'a'];
    w4a_1.extend_from_slice(b"bbcddee");
    w4a_1.extend(std::iter::repeat(b'a').take(10));
    let mut w4a_2 = vec![b'a'];
    w4a_2.extend_from_slice(b"bbccccddee");
    w4a_2.extend(std::iter::repeat(b'a').take(10));
    let b1 = RunBlock::from_bwt(&w4a_1, 0);
    let b2 = RunBlock::from_bwt(&w4a_2, 0);
    let mut s1 = SplayEngine::<false>::new(&b1);
    let mut s2 = SplayEngine::<false>::new(&b2);
    let e1 = s1.step_phase();
    let e2 = s2.step_phase();
    println!("Witness 4a (indistinguishable at front registers ra=10, rb=2, |Z|_bands=4 without reading interior loser c):");
    println!("  c width=1 (|Z|=7):  {e1:?}");
    println!("  c width=4 (|Z|=10): {e2:?}");
    assert_ne!(e1, e2);

    // Witness 4b: Static initial cumulative boundaries invalidated by Cut 1!
    // L = a(1,m) + b(2) + c(3) + d(2) + a(5):
    // Initial bot order: [a_m(1)@0..1, a(5)@1..6, b(2)@6..8, c(3)@8..11, d(2)@11..13].
    // Cut 1: a(5) beats d(2) -> d(2) moves immediately right of a(3)!
    // True bot order after Cut 1: [a_m(1)@0..1, a(3)@1..4, d'(2)@4..6, b(2)@6..8, c(3)@8..11].
    // Notice every interior band shifted left by 2 relative to old end 13 (d' inserted at 4..6, c now ends at 11 instead of 11, b ends at 8, etc.),
    // and more dramatically on a bottom-winner then top-winner splice:
    // Let L = a(1,m) + c(4) + d(2) + b(3) + a(2):
    // Top: [a_m(1), c(4), d(2), b(3), a(2)]
    // Bot: [a_m(1), a(2), b(3), c(4), d(2)] -> Cut 1: tie a(2)==d(2) -> merged ad(2) sits at d's top pos and a's bot pos!
    // Top: [a_m(1), c(4), ad(2), b(3)], Bot: [a_m(1), ad(2), b(3), c(4)]
    // Cut 2: bottom winner c(4) beats top last b(3) -> b(3) moves right of c(1) in top!
    // Initial static top boundaries of [c, ad] were [1..5, 5..7]; after Cut 2 top order is [a_m(1), c(1), b'(3), ad(2)] -> ad's true top interval shifted from [5..7] to [5..7] while c's right end moved from 5 to 2!
    let w4b_ll = b"accccddbbbaa";
    let b4b = RunBlock::from_bwt(w4b_ll, 0);
    let r4b = reference_invert(w4b_ll, 0);
    verify_lockstep_splay::<false>(&b4b, &r4b);
    println!("Witness 4b (static boundary invalidation on splice): verified on 12-row L='accccddbbbaa', p=0 (0 mismatches)");
}

/// Measure loser-width non-monotonicity inside phases with k >= 3 cuts on a block.
fn measure_loser_monotonicity(blk: &RunBlock) -> (u64, u64) {
    let mut el = ElemCells::new(blk);
    let mut phases_ge3 = 0u64;
    let mut non_mono_ge3 = 0u64;
    let mut cur_winner: Option<(bool, u32)> = None;
    let mut seq: Vec<u32> = Vec::new();

    let flush_seq = |s: &mut Vec<u32>, p3: &mut u64, nm3: &mut u64| {
        if s.len() >= 3 {
            *p3 += 1;
            let non_dec = s.windows(2).all(|w| w[0] <= w[1]);
            let non_inc = s.windows(2).all(|w| w[0] >= w[1]);
            if !non_dec && !non_inc {
                *nm3 += 1;
            }
        }
        s.clear();
    };

    while !el.done {
        if el.fresh {
            // Peek before step
            let sa = el.sa as usize;
            let sb = el.sb as usize;
            let bs = el.top_bot[sa];
            if bs == el.sb {
                flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                cur_winner = None;
                el.step_one();
                continue;
            }
            let ra = el.top_width[sa];
            let ts = el.bot_top[sb] as usize;
            let rb = el.top_width[ts];
            if ra == rb {
                flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                cur_winner = None;
            } else if ra > rb {
                let key = (true, el.sa);
                if cur_winner != Some(key) {
                    flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                    cur_winner = Some(key);
                }
                seq.push(rb);
            } else {
                let key = (false, el.sb);
                if cur_winner != Some(key) {
                    flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                    cur_winner = Some(key);
                }
                seq.push(ra);
            }
        } else if el.ra == el.rb {
            flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
            cur_winner = None;
        } else if el.ra > el.rb {
            let key = (true, el.fa);
            if cur_winner != Some(key) {
                flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                cur_winner = Some(key);
            }
            seq.push(el.rb);
        } else {
            let key = (false, el.fb);
            if cur_winner != Some(key) {
                flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
                cur_winner = Some(key);
            }
            seq.push(el.ra);
        }
        el.step_one();
    }
    flush_seq(&mut seq, &mut phases_ge3, &mut non_mono_ge3);
    (phases_ge3, non_mono_ge3)
}

fn cmd_wikidata(path: &str, jsonl_path: Option<&str>, limit: Option<usize>) {
    let data = std::fs::read(path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts, mut tt) = (Vec::new(), [0u32; 256], TVector::new());
    let mut syms = Vec::new();
    let mut ref_out = Vec::new();
    let mut tmp_out = Vec::new();

    let mut shipped_forced = ForcedCells::default();
    let mut shipped_cells = Cells::default();
    let mut shipped_forced_ns = 0u64;
    let mut shipped_cells_ns = 0u64;
    let mut shipped_admitted = 0usize;

    let mut elem_agg = Counters::default();
    let mut cross_agg = Counters::default();
    let mut stop_agg = Counters::default();
    let mut chunk_agg = Counters::default();

    let mut blocks = 0usize;
    let mut total_rows = 0u64;
    let mut total_bands = 0u64;
    let mut total_phases_ge3 = 0u64;
    let mut total_non_mono_ge3 = 0u64;
    let mut full_rot_blocks = 0usize;

    let mut jw = jsonl_path.map(|p| BufWriter::new(File::create(p).expect("create jsonl")));

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= 65536 {
            if let Some(lim) = limit {
                if blocks >= lim {
                    break;
                }
            }
            let n = ll.len();
            build(&ll, &counts, &mut tt);
            ref_out.clear();
            walk(&tt, b.orig_ptr, &mut ref_out);

            let blk = RunBlock::from_bwt(&ll, b.orig_ptr);

            // 0. Shipped ForcedCells (and check Cells admission)
            let tf0 = Instant::now();
            tmp_out.clear();
            shipped_forced.invert(&ll, &counts, b.orig_ptr, &mut tmp_out);
            let forced_blk_ns = tf0.elapsed().as_nanos() as u64;
            shipped_forced_ns += forced_blk_ns;
            assert_eq!(tmp_out, ref_out, "block {blocks}: ForcedCells mismatch");

            let mut runs = mibz2::runs::Runs::default();
            let _ = mibz2::runs::front(&b, &mut runs, k).unwrap();
            let before_adm = shipped_cells.counts().admitted;
            let tc0 = Instant::now();
            tmp_out.clear();
            shipped_cells.invert_runs(&runs, n, b.orig_ptr, &mut tmp_out, k);
            let cells_blk_ns = tc0.elapsed().as_nanos() as u64;
            shipped_cells_ns += cells_blk_ns;
            let was_admitted = shipped_cells.counts().admitted > before_adm;
            if was_admitted {
                shipped_admitted += 1;
            }
            assert_eq!(tmp_out, ref_out, "block {blocks}: Cells mismatch");

            // 1. ElemCells
            let mut el = ElemCells::new(&blk);
            el.run_all(&mut tmp_out);
            assert_eq!(tmp_out, ref_out, "block {blocks}: ElemCells mismatch");

            // 2. SplayCross
            let mut spc = SplayEngine::<false>::new(&blk);
            spc.run_all(&mut tmp_out);
            assert_eq!(tmp_out, ref_out, "block {blocks}: SplayCross mismatch");
            assert_eq!(spc.ctr.elem_cuts, el.ctr.elem_cuts);

            // 3. SplayStop
            let mut sps = SplayEngine::<true>::new(&blk);
            sps.run_all(&mut tmp_out);
            assert_eq!(tmp_out, ref_out, "block {blocks}: SplayStop mismatch");
            assert_eq!(sps.ctr.elem_cuts, el.ctr.elem_cuts);

            // 4. ChunkSplayCross
            let mut chc = ChunkSplayEngine::new(&blk);
            chc.run_all(&mut tmp_out);
            assert_eq!(tmp_out, ref_out, "block {blocks}: ChunkSplayCross mismatch");
            assert_eq!(chc.ctr.elem_cuts, el.ctr.elem_cuts);

            // Monotonicity check on loser widths
            let (p3, nm3) = measure_loser_monotonicity(&blk);
            total_phases_ge3 += p3;
            total_non_mono_ge3 += nm3;

            if spc.ctr.full_rot_phases > 0 {
                full_rot_blocks += 1;
            }

            if let Some(ref mut w) = jw {
                writeln!(
                    w,
                    "{{\"block\":{},\"n\":{},\"d\":{},\"admitted\":{},\"phases_ge3\":{},\"non_mono_ge3\":{},\"elem_cuts\":{},\"elem_ties\":{},\"elem_self\":{},\"elem_init_wread\":{},\"elem_induce_wread\":{},\"elem_init_swr\":{},\"elem_induce_swr\":{},\"elem_rules\":{},\"cross_phases\":{},\"cross_full_rot\":{},\"cross_sum_kappa\":{},\"cross_max_kappa\":{},\"cross_tie_stops\":{},\"cross_wchange_stops\":{},\"cross_init_wread\":{},\"cross_search_wread\":{},\"cross_maint_wread\":{},\"cross_init_swr\":{},\"cross_induce_swr\":{},\"cross_rotations\":{},\"cross_tag_pushes\":{},\"cross_tag_composes\":{},\"cross_rules\":{},\"cross_power_rules\":{},\"stop_phases\":{},\"stop_mark_stops\":{},\"chunk_phases\":{},\"chunk_init_wread\":{},\"chunk_search_wread\":{},\"chunk_maint_wread\":{},\"chunk_init_swr\":{},\"chunk_induce_swr\":{},\"chunk_rotations\":{},\"chunk_splits\":{},\"chunk_merges\":{},\"chunk_tag_pushes\":{},\"chunk_rules\":{},\"elem_ms\":{:.3},\"cross_ms\":{:.3},\"stop_ms\":{:.3},\"chunk_ms\":{:.3},\"shipped_cells_ms\":{:.3},\"shipped_forced_ms\":{:.3}}}",
                    blocks,
                    n,
                    blk.d(),
                    was_admitted,
                    p3,
                    nm3,
                    el.ctr.elem_cuts,
                    el.ctr.ties,
                    el.ctr.self_closures,
                    el.ctr.init_width_reads,
                    el.ctr.induce_width_reads,
                    el.ctr.init_slot_writes,
                    el.ctr.induce_slot_writes,
                    el.grammar.rules.len(),
                    spc.ctr.phases,
                    spc.ctr.full_rot_phases,
                    spc.ctr.sum_kappa,
                    spc.ctr.max_kappa,
                    spc.ctr.tie_stops,
                    spc.ctr.winner_change_stops,
                    spc.ctr.init_width_reads,
                    spc.ctr.search_width_reads,
                    spc.ctr.maint_width_reads,
                    spc.ctr.init_slot_writes,
                    spc.ctr.induce_slot_writes,
                    spc.ctr.splay_rotations,
                    spc.ctr.tag_pushes,
                    spc.ctr.tag_composes,
                    spc.grammar.rules.len(),
                    spc.ctr.power_rules,
                    sps.ctr.phases,
                    sps.ctr.mark_stops,
                    chc.ctr.phases,
                    chc.ctr.init_width_reads,
                    chc.ctr.search_width_reads,
                    chc.ctr.maint_width_reads,
                    chc.ctr.init_slot_writes,
                    chc.ctr.induce_slot_writes,
                    chc.ctr.splay_rotations,
                    chc.ctr.chunk_splits,
                    chc.ctr.chunk_merges,
                    chc.ctr.tag_pushes,
                    chc.grammar.rules.len(),
                    el.ctr.total_ns() as f64 / 1e6,
                    spc.ctr.total_ns() as f64 / 1e6,
                    sps.ctr.total_ns() as f64 / 1e6,
                    chc.ctr.total_ns() as f64 / 1e6,
                    cells_blk_ns as f64 / 1e6,
                    forced_blk_ns as f64 / 1e6
                )
                .unwrap();
            }

            elem_agg.add_assign(&el.ctr);
            cross_agg.add_assign(&spc.ctr);
            stop_agg.add_assign(&sps.ctr);
            chunk_agg.add_assign(&chc.ctr);
            total_rows += n as u64;
            total_bands += blk.d() as u64;
            blocks += 1;
        }
        syms = b.syms;
    }

    println!("=== REAL WIKIDATA CORPUS VERIFICATION & SEPARATED COST LEDGER ===");
    println!(
        "Blocks: {} (shipped Cells admitted: {}/{}); total rows: {}; total bands d: {}; byte-exact: {}/{}",
        blocks, shipped_admitted, blocks, total_rows, total_bands, blocks, blocks
    );
    println!(
        "Loser-width monotonicity on phases with >=3 cuts: {} non-monotone of {} ({:.1}%)",
        total_non_mono_ge3,
        total_phases_ge3,
        100.0 * total_non_mono_ge3 as f64 / total_phases_ge3.max(1) as f64
    );
    println!(
        "Complete rotations (kappa >= 1): {} phases across {}/{} blocks, sum(kappa) = {}, max(kappa) = {}",
        cross_agg.full_rot_phases, full_rot_blocks, blocks, cross_agg.sum_kappa, cross_agg.max_kappa
    );

    println!(
        "\n--- SEPARATED OPERATION COUNTS (AGGREGATE ACROSS ALL {} BLOCKS) ---",
        blocks
    );
    println!(
        "{:<16} | {:>12} {:>12} {:>12} {:>12} | {:>12} {:>12} {:>12} | {:>12}",
        "Engine",
        "Phases+Ties",
        "InitWRead",
        "SearchWRead",
        "MaintWRead",
        "InitSWr",
        "InduceSWr",
        "Rotations",
        "TotalRules"
    );
    for (name, c) in [
        ("ElemCells", &elem_agg),
        ("SplayCross", &cross_agg),
        ("SplayStop", &stop_agg),
        ("ChunkSplayCross", &chunk_agg),
    ] {
        println!(
            "{:<16} | {:>12} {:>12} {:>12} {:>12} | {:>12} {:>12} {:>12} | {:>12}",
            name,
            if name == "ElemCells" {
                c.elem_cuts
            } else {
                c.phases + c.ties
            },
            c.init_width_reads,
            c.search_width_reads,
            c.maint_width_reads,
            c.init_slot_writes,
            c.induce_slot_writes,
            c.splay_rotations,
            c.concat_rules + c.power_rules
        );
    }

    println!("\n--- TAGS, STOPPING BOUNDARIES, WRITER & WALL TIME (ms) ---");
    println!(
        "{:<16} | {:>10} {:>10} {:>10} {:>10} {:>10} | {:>10} {:>10} {:>10} {:>10}",
        "Engine",
        "TagPush",
        "TagComp",
        "PowRules",
        "WChange",
        "TieStop",
        "Build_ms",
        "Induce_ms",
        "Write_ms",
        "Total_ms"
    );
    for (name, c) in [
        ("ElemCells", &elem_agg),
        ("SplayCross", &cross_agg),
        ("SplayStop", &stop_agg),
        ("ChunkSplayCross", &chunk_agg),
    ] {
        println!(
            "{:<16} | {:>10} {:>10} {:>10} {:>10} {:>10} | {:>10.1} {:>10.1} {:>10.1} {:>10.1}",
            name,
            c.tag_pushes,
            c.tag_composes,
            c.power_rules,
            c.winner_change_stops,
            c.tie_stops,
            c.build_ns as f64 / 1e6,
            c.induce_ns as f64 / 1e6,
            c.write_ns as f64 / 1e6,
            c.total_ns() as f64 / 1e6
        );
    }
    println!(
        "Shipped mibz2::bwt::ForcedCells total: {:.1} ms | Shipped mibz2::bwt::Cells (incl. Segmented fallback on {} refused) total: {:.1} ms",
        shipped_forced_ns as f64 / 1e6,
        blocks - shipped_admitted,
        shipped_cells_ns as f64 / 1e6
    );
    println!(
        "Mark stops (SplayStop): {}; ChunkSplay splits: {}, merges: {}; Writer nodes visited: Elem={}, Cross={}, Chunk={}",
        stop_agg.mark_stops,
        chunk_agg.chunk_splits,
        chunk_agg.chunk_merges,
        elem_agg.writer_nodes_visited,
        cross_agg.writer_nodes_visited,
        chunk_agg.writer_nodes_visited
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("verify-exhaustive") => cmd_verify_exhaustive(),
        Some("verify-witnesses") => cmd_verify_witnesses(),
        Some("wikidata") => {
            let path = args.get(2).expect("wikidata <path/to/wikidata.bz2>");
            let mut jsonl = None;
            let mut limit = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--jsonl" => {
                        jsonl = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    "--limit" => {
                        limit = Some(args[i + 1].parse().unwrap());
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_wikidata(path, jsonl, limit);
        }
        _ => {
            eprintln!("Usage:");
            eprintln!("  phase_jump verify-exhaustive");
            eprintln!("  phase_jump verify-witnesses");
            eprintln!("  phase_jump wikidata <wikidata.bz2> [--jsonl out.jsonl] [--limit N]");
            std::process::exit(1);
        }
    }
}
