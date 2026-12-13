#![forbid(unsafe_code)]

//! Exhaustive synthetic, feedback, malformed/cyclic, and counterexample guard suite.

use crate::disclose::{DiscloseError, TsLinkedState, TsRefState};
use crate::open_kernel::{First, Kernel};

/// Compute plain inverse BWT from column `l` and primary `p`, plus cycle length.
fn plain_ibwt(l: &[u8], p: usize) -> (Vec<u8>, usize) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &c in l {
        counts[usize::from(c)] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0;
    for a in 0..256 {
        starts[a] = acc;
        acc += counts[a];
    }
    let mut lf = vec![0usize; n];
    let mut cur = starts;
    for (i, &c) in l.iter().enumerate() {
        let a = usize::from(c);
        lf[i] = cur[a];
        cur[a] += 1;
    }
    // Invert LF: inv_lf[f] = l
    let mut inv_lf = vec![0usize; n];
    let mut f_byte = vec![0u8; n];
    for (i, &f) in lf.iter().enumerate() {
        inv_lf[f] = i;
        f_byte[f] = l[i];
    }
    let mut out = Vec::with_capacity(n);
    let mut x = p;
    let mut period = 0;
    loop {
        out.push(f_byte[x]);
        x = inv_lf[x];
        period += 1;
        if x == p || period == n {
            break;
        }
    }
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
    (out, period)
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut w = 0usize;
        while i < l.len() && l[i] == c && w < 127 {
            i += 1;
            w += 1;
        }
        recs.push((u16::from(c) << 8) | (w as u16));
    }
    recs
}

/// Run a strip list `(l, f, w, byte)` through `TS-Ref`, `TS-Linked`, and `TS-BTree`,
/// verifying exact agreement on success/cycle-refusal and band-for-band equality.
fn check_strip_system(
    n: u32,
    strips: &[(u32, u32, u32, u8)],
    ts_ref: &mut TsRefState,
    ts_link: &mut TsLinkedState,
    kernel_ref: &mut Kernel,
    kernel_link: &mut Kernel,
    kernel_bt: &mut Kernel,
) -> Result<(usize, usize), DiscloseError> {
    let total_w: u32 = strips.iter().map(|s| s.2).sum();
    let m = n - total_w;
    let mut f = First {
        m,
        ..First::default()
    };
    f.thin[0] = m;

    let ns = strips.len();
    for k in [&mut *kernel_ref, &mut *kernel_link, &mut *kernel_bt] {
        k.edges.resize(3 * ns, 0);
        for (i, &(l, ff, w, c)) in strips.iter().enumerate() {
            k.edges[3 * i] = l;
            k.edges[3 * i + 1] = ff;
            k.edges[3 * i + 2] = (w << 8) | u32::from(c);
        }
    }

    let r1 = ts_ref.run_into_kernel(kernel_ref, &f, ns, n, true);
    let r2 = ts_link.run_linked_dense_into_kernel(kernel_link, &f, ns, n, true);
    let r3 = ts_link.run_linked_btree_into_kernel(kernel_bt, &f, ns, n);

    match (r1, r2, r3) {
        (Err(e1), Err(e2), Err(e3)) => {
            assert_eq!(e1, e2);
            assert_eq!(e1, e3);
            Err(e1)
        }
        (Ok((_, s1)), Ok((_, s2)), Ok((_, s3))) => {
            assert_eq!(s1.joins, s2.joins, "joins mismatch TS-Ref vs TS-Linked");
            assert_eq!(s1.joins, s3.joins, "joins mismatch TS-Ref vs TS-BTree");
            assert_eq!(s1.bands, s2.bands, "bands mismatch TS-Ref vs TS-Linked");
            assert_eq!(s1.bands, s3.bands, "bands mismatch TS-Ref vs TS-BTree");
            let b1 = kernel_ref.export_spelled_bands();
            let b2 = kernel_link.export_spelled_bands();
            let b3 = kernel_bt.export_spelled_bands();
            assert_eq!(b1, b2, "spelled bands mismatch TS-Ref vs TS-Linked");
            assert_eq!(b1, b3, "spelled bands mismatch TS-Ref vs TS-BTree");
            Ok((s1.joins, s1.bands))
        }
        _ => panic!("disagreement on cycle refusal among TS-Ref / TS-Linked / TS-BTree"),
    }
}

/// Build `aa2eacc9`'s 4-letter `ladder` counterexample of parameter `m` (`m` decreasing zero
/// runs of widths `2m-1, 2m-2, ..., m`). Returns `(n, zero_strips)` where disclosing the `m`
/// zero strips widest-first forces Theta(m^2) joins with zero feedback.
fn ladder_zero_strips(m: u32) -> (u32, Vec<(u32, u32, u32, u8)>) {
    // 2m nonzero slots before zero runs, 1 between each consecutive pair, 0 after.
    let mut strips = Vec::with_capacity(m as usize);
    let mut l = 2 * m;
    let mut f = 0u32;
    for i in 0..m {
        let w = 2 * m - 1 - i;
        strips.push((l, f, w, 0u8));
        l += w + 1;
        f += w;
    }
    let n = l - 1; // no trailing nonzero slot
    (n, strips)
}

/// Run the full guard suite and return a concise summary string.
pub fn run_all_guards() -> String {
    let mut ts_ref = TsRefState::default();
    let mut ts_link = TsLinkedState::default();
    let mut k_ref = Kernel::default();
    let mut k_link = Kernel::default();
    let mut k_bt = Kernel::default();
    let mut k_open = Kernel::default();
    let mut out_open = Vec::new();
    let mut out_link = Vec::new();
    let mut dec_open = Vec::new();
    let mut dec_link = Vec::new();
    let kernels = mibz2::Kernels::detect();

    // 1. Exhaustive binary columns n = 2..=8
    let mut binary_valid = 0usize;
    let mut binary_cycles_refused = 0usize;
    let mut binary_partial_ok = 0usize;
    for n in 2..=8usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
            let recs = records_of(&l);
            let mut counts = [0u32; 2];
            for &c in &l {
                counts[usize::from(c)] += 1;
            }
            // Test partial strip systems (every maximal run of width >= 2, no mark) -> catches internal cycles!
            let mut f_pos = [0u32, counts[0]];
            let mut partial_strips = Vec::new();
            let mut i = 0;
            while i < n {
                let c = l[i];
                let start = i;
                while i < n && l[i] == c {
                    i += 1;
                }
                let w = (i - start) as u32;
                let ff = f_pos[usize::from(c)];
                f_pos[usize::from(c)] += w;
                if w >= 2 {
                    partial_strips.push((start as u32, ff, w, c));
                }
            }
            match check_strip_system(
                n as u32,
                &partial_strips,
                &mut ts_ref,
                &mut ts_link,
                &mut k_ref,
                &mut k_link,
                &mut k_bt,
            ) {
                Ok(_) => binary_partial_ok += 1,
                Err(DiscloseError::InternalCycle) => binary_cycles_refused += 1,
            }

            // For single-cycle binary BWTs, verify full decode at LIMIT=0 and LIMIT=1 against plain_ibwt
            let (expected, period) = plain_ibwt(&l, 0);
            if period == n {
                binary_valid += 1;
                for limit in [0u32, 1u32] {
                    let (f, ns, heads, _first) =
                        k_link.pass1_for_disclose(&recs, false, n as u32, 0, limit, &mut out_link);
                    let (cursors, _) = ts_link
                        .run_linked_dense_into_kernel(&mut k_link, &f, ns, n as u32, false)
                        .expect("valid BWT cannot have internal cycle");
                    let mut st = crate::open_kernel::Counts::default();
                    let _ = k_link.wire_and_walk_timed(
                        &f,
                        n,
                        &cursors,
                        &heads,
                        &mut out_link,
                        &mut dec_link,
                        kernels,
                        &mut st,
                    );
                    assert_eq!(out_link, expected, "binary n={n} mask={mask} limit={limit}");
                }
                // Also test LIMIT=0 direct SLP DFS and Memo
                for memo in [false, true] {
                    let _ = ts_link
                        .run_limit0_timed(
                            &mut k_link,
                            &recs,
                            n,
                            0,
                            memo,
                            &mut out_link,
                            &mut dec_link,
                            kernels,
                        )
                        .expect("limit0 valid binary");
                    assert_eq!(out_link, expected, "binary limit0 memo={memo}");
                }
            }
        }
    }

    // 2. aa2eacc9 n=5 feedback witness: F[0,3)->L[2,5) and F[4,5)->L[1,2)
    let (j_n5, b_n5) = check_strip_system(
        5,
        &[(2, 0, 3, b'a'), (1, 4, 1, b'b')],
        &mut ts_ref,
        &mut ts_link,
        &mut k_ref,
        &mut k_link,
        &mut k_bt,
    )
    .expect("n=5 feedback witness");
    assert_eq!(
        j_n5, 3,
        "n=5 witness must take exactly 3 joins (2 + 1 extra)"
    );
    assert_eq!(b_n5, 1, "n=5 witness leaves 1 exterior band");

    // 3. Width-100 single-strip shift-by-1 self-feedback witness: F[0,100)->L[1,101) in n=101
    let (j_shift, b_shift) = check_strip_system(
        101,
        &[(1, 0, 100, b'z')],
        &mut ts_ref,
        &mut ts_link,
        &mut k_ref,
        &mut k_link,
        &mut k_bt,
    )
    .expect("shift-by-1 self-feedback witness");
    assert_eq!(j_shift, 100, "shift-by-1 of width 100 must take 100 joins");
    assert_eq!(b_shift, 1);
    let bands_shift = k_link.export_spelled_bands();
    assert_eq!(bands_shift[0].2.len(), 101); // 100 'z' + terminal byte 0

    // 4. aa2eacc9 4-letter ladder counterexample (m=20 and m=100)
    let (n20, lad20) = ladder_zero_strips(20);
    let (j_lad20, _) = check_strip_system(
        n20,
        &lad20,
        &mut ts_ref,
        &mut ts_link,
        &mut k_ref,
        &mut k_link,
        &mut k_bt,
    )
    .expect("ladder m=20");
    let (n100, lad100) = ladder_zero_strips(100);
    let (j_lad100, _) = check_strip_system(
        n100,
        &lad100,
        &mut ts_ref,
        &mut ts_link,
        &mut k_ref,
        &mut k_link,
        &mut k_bt,
    )
    .expect("ladder m=100");
    // Widest-first must scale quadratically: j_lad100 / j_lad20 >> 5 (near 25x)
    assert!(
        j_lad100 > 15 * j_lad20,
        "ladder quadratic scaling expected: m=20 -> {j_lad20}, m=100 -> {j_lad100}"
    );

    // 5a. Periodic single-symbol block (n=500, all 'A' -> 500 1-cycles): thick strips have f==l
    // so thick-span disclosure cleanly refuses with InternalCycle (production needs fallback or
    // self-cycle drop like endpoint.rs:434). Single-row n=1 and LIMIT>=n (ns=0) succeed cleanly.
    {
        let l = vec![b'A'; 500];
        let recs = records_of(&l);
        for &p in &[0u32, 250u32, 499u32] {
            let (f, ns, _heads, _) =
                k_link.pass1_for_disclose(&recs, false, 500, p, 16, &mut out_link);
            assert!(ns > 0);
            let res = ts_link.run_linked_dense_into_kernel(&mut k_link, &f, ns, 500, false);
            assert!(matches!(res, Err(DiscloseError::InternalCycle)));
        }
    }

    // 5b. Valid single-cycle boundary BWT blocks: n=1, LIMIT>=n, and 500-row single-cycle run
    // (BWT of "AAAA...AB" has L = "BAAA...AA" with one 'B' at index 0, single cycle of period 500!)
    let mut single_cycle_500 = vec![b'A'; 500];
    single_cycle_500[0] = b'B';
    for &(ref l_ref, p, limit) in &[
        (vec![b'A'], 0u32, 16u32),
        (vec![b'A'], 0, 0),
        (vec![b'A'; 500], 250, 1000), // ns == 0 (all thin)
        (single_cycle_500.clone(), 0, 16),
        (single_cycle_500.clone(), 250, 16),
        (single_cycle_500.clone(), 499, 16),
        (single_cycle_500.clone(), 250, 0),
    ] {
        let len = l_ref.len();
        let recs = records_of(l_ref);
        let (_, _, crc_open) = k_open.run_open_timed(
            &recs,
            false,
            len,
            p,
            limit,
            &mut out_open,
            &mut dec_open,
            kernels,
        );
        if limit == 0 {
            let (_, _, crc_l0) = ts_link
                .run_limit0_timed(
                    &mut k_link,
                    &recs,
                    len,
                    p,
                    false,
                    &mut out_link,
                    &mut dec_link,
                    kernels,
                )
                .expect("valid boundary limit0");
            assert_eq!(out_link, out_open);
            assert_eq!(crc_l0, crc_open);
        } else {
            let (f, ns, heads, _) =
                k_link.pass1_for_disclose(&recs, false, len as u32, p, limit, &mut out_link);
            let (cursors, _) = ts_link
                .run_linked_dense_into_kernel(&mut k_link, &f, ns, len as u32, false)
                .expect("valid boundary linked");
            let mut st = crate::open_kernel::Counts::default();
            let (_, _, _, crc_link) = k_link.wire_and_walk_timed(
                &f,
                len,
                &cursors,
                &heads,
                &mut out_link,
                &mut dec_link,
                kernels,
                &mut st,
            );
            assert_eq!(out_link, out_open);
            assert_eq!(crc_link, crc_open);
        }
    }

    format!(
        "PASS guards: binary(n<=8) valid_bwt={binary_valid} partial_ok={binary_partial_ok} cycles_refused={binary_cycles_refused}; n5_fb_joins={j_n5}; shift100_joins={j_shift}; ladder(m=20->100)_joins={j_lad20}->{j_lad100}; periodic_allA_refused=3/3; valid_boundaries=7/7"
    )
}
