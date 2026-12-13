//! E0 exhaustive conformance checks and constructive counterexamples (W1-W4)
//! for bottom-order successor live-twin reuse in W16 Cells.

use std::collections::HashSet;

use crate::cells_model::{
    census_block, desc_len, desc_off, desc_raw_len, direct_lf_invert, is_rule, make_desc,
    records_from_column, rule_idx, BlockInput, CellsWorkspace, CensusStats, MARK, NONE, RULE_TAG,
    SMALL,
};

/// Compute the BWT `(L, orig_ptr)` of a non-empty byte slice `text`.
pub fn bwt_encode(text: &[u8]) -> (Vec<u8>, u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = text[(a + k) % n];
            let cb = text[(b + k) % n];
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
        ll.push(text[(start + n - 1) % n]);
    }
    (ll, orig_ptr)
}

#[derive(Debug, Default)]
pub struct E0Summary {
    pub binary_cases: usize,
    pub ternary_cases: usize,
    pub random_cases: usize,
    pub total_cases: usize,
    pub total_cells: u64,
    pub marked_barrier_small: u64,
    pub marked_barrier_long: u64,
    pub other_live_small: u64,
    pub other_live_long: u64,
    pub len_fp_small: u64,
    pub len_fp_long: u64,
    pub len_ends_fp_small: u64,
    pub len_ends_fp_long: u64,
    pub len_split_fp_long: u64,
    pub marked_barrier_witness: Option<(Vec<u8>, u32)>,
}

/// Deterministic xorshift64* PRNG (no external dependencies).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn check_one_case(
    ll: &[u8],
    p: u32,
    ws: &mut CellsWorkspace,
    out: &mut Vec<u8>,
    check_dlist: bool,
) -> CensusStats {
    let n = ll.len();
    let expected = direct_lf_invert(ll, p);
    let recs = records_from_column(ll);
    let blk = BlockInput {
        id: 0,
        n,
        p,
        recs: recs.clone(),
        admitted: false,
    };

    // Arm A: Baseline + unmodified write_owned
    ws.slots(n, &recs, p, false);
    let ra = ws.induce_baseline();
    out.clear();
    ws.write_owned(ra.word, n, out);
    assert_eq!(*out, expected, "Arm A mismatch on L={ll:?} p={p}");

    // Arm B: Inline-only <=16B successor reuse + unmodified write_owned
    ws.slots(n, &recs, p, true);
    let rb = ws.induce_inline_succ();
    assert_eq!(rb.cells, ra.cells);
    out.clear();
    ws.write_owned(rb.word, n, out);
    assert_eq!(*out, expected, "Arm B mismatch on L={ll:?} p={p}");

    // Arm C: Inductive inline+long successor reuse + sharing-aware writer
    ws.slots(n, &recs, p, true);
    let rc = ws.induce_succ_generic::<true, false>(check_dlist);
    assert_eq!(rc.cells, ra.cells);
    out.clear();
    ws.write_owned_shared(rc.word, n, out);
    assert_eq!(*out, expected, "Arm C mismatch on L={ll:?} p={p}");

    // Arm C+: Inductive + 1-step marked-barrier skip + sharing-aware writer
    ws.slots(n, &recs, p, true);
    let rcp = ws.induce_succ_generic::<true, true>(false);
    assert_eq!(rcp.cells, ra.cells);
    out.clear();
    ws.write_owned_shared(rcp.word, n, out);
    assert_eq!(*out, expected, "Arm C+ mismatch on L={ll:?} p={p}");

    // Arm D: Long-only raw successor without <=16B canonicalisation + sharing-aware writer
    ws.slots(n, &recs, p, true);
    let rd = ws.induce_succ_generic::<false, false>(false);
    assert_eq!(rd.cells, ra.cells);
    out.clear();
    ws.write_owned_shared(rd.word, n, out);
    assert_eq!(*out, expected, "Arm D mismatch on L={ll:?} p={p}");

    let st = census_block(&blk);
    assert_eq!(
        st.dup_other_live_small, 0,
        "Theorem violation: live unmarked small twin outside S / next(M) on L={ll:?} p={p}"
    );
    assert_eq!(
        st.dup_other_live_long, 0,
        "Theorem violation: live unmarked long twin outside S / next(M) on L={ll:?} p={p}"
    );
    st
}

/// Run the full E0 exhaustive + random conformance suite and verify all W1-W4 witnesses.
pub fn run_e0() -> E0Summary {
    let mut summary = E0Summary::default();
    let mut ws = CellsWorkspace::new();
    let mut out = Vec::new();
    let mut seen_cols: HashSet<(Vec<u8>, u32)> = HashSet::new();

    // 1. All binary strings of length 2..=12 (unique (L, p) pairs; covers every primitive
    //    binary BWT column with every primary position, plus periodic columns).
    for n in 2..=12usize {
        for mask in 0..(1u32 << n) {
            let mut text = vec![0u8; n];
            for (i, byte) in text.iter_mut().enumerate() {
                *byte = b'a' + (((mask >> i) & 1) as u8);
            }
            let (ll, p) = bwt_encode(&text);
            if !seen_cols.insert((ll.clone(), p)) {
                continue;
            }
            let st = check_one_case(&ll, p, &mut ws, &mut out, n <= 10);
            summary.binary_cases += 1;
            summary.total_cells += st.cells_total;
            summary.marked_barrier_small += st.dup_marked_barrier_small;
            summary.marked_barrier_long += st.dup_marked_barrier_long;
            summary.other_live_small += st.dup_other_live_small;
            summary.other_live_long += st.dup_other_live_long;
            summary.len_fp_small += st.len_filter_fp_small;
            summary.len_fp_long += st.len_filter_fp_long;
            summary.len_ends_fp_small += st.len_ends_fp_small;
            summary.len_ends_fp_long += st.len_ends_fp_long;
            summary.len_split_fp_long += st.len_split_fp_long;
            if summary.marked_barrier_witness.is_none()
                && (st.dup_marked_barrier_small > 0 || st.dup_marked_barrier_long > 0)
            {
                summary.marked_barrier_witness = Some((ll, p));
            }
        }
    }

    // 2. All ternary strings of length 2..=7 (every unique (L, p)).
    seen_cols.clear();
    for n in 2..=7usize {
        let total = 3usize.pow(n as u32);
        for mut code in 0..total {
            let mut text = vec![0u8; n];
            for byte in &mut text {
                *byte = b'a' + (code % 3) as u8;
                code /= 3;
            }
            let (ll, p) = bwt_encode(&text);
            if !seen_cols.insert((ll.clone(), p)) {
                continue;
            }
            let st = check_one_case(&ll, p, &mut ws, &mut out, true);
            summary.ternary_cases += 1;
            summary.total_cells += st.cells_total;
            summary.marked_barrier_small += st.dup_marked_barrier_small;
            summary.marked_barrier_long += st.dup_marked_barrier_long;
            summary.other_live_small += st.dup_other_live_small;
            summary.other_live_long += st.dup_other_live_long;
            summary.len_fp_small += st.len_filter_fp_small;
            summary.len_fp_long += st.len_filter_fp_long;
            summary.len_ends_fp_small += st.len_ends_fp_small;
            summary.len_ends_fp_long += st.len_ends_fp_long;
            summary.len_split_fp_long += st.len_split_fp_long;
            if summary.marked_barrier_witness.is_none()
                && (st.dup_marked_barrier_small > 0 || st.dup_marked_barrier_long > 0)
            {
                summary.marked_barrier_witness = Some((ll, p));
            }
        }
    }

    // 3. 1,000 seeded random blocks (n in 8..=64, alphabet 2..=16) plus structured long blocks
    //    that force >16B rules.
    let mut rng = Rng(0x5EED_C311_50CC_0001);
    for case in 0..1000usize {
        let sigma = 2 + (rng.next() % 15) as u8; // 2..=16
        let n = if case < 200 {
            32 + (rng.next() % 33) as usize
        } else {
            8 + (rng.next() % 57) as usize
        };
        let mut text = vec![0u8; n];
        if case % 4 == 0 {
            // Structured repetitive motif to exercise >16B rules and duplicates
            let motif_len = 2 + (rng.next() % 7) as usize;
            let mut motif = vec![0u8; motif_len];
            for b in &mut motif {
                *b = b'a' + (rng.next() % sigma as u64) as u8;
            }
            for (i, b) in text.iter_mut().enumerate() {
                if rng.next().is_multiple_of(9) {
                    *b = b'a' + (rng.next() % sigma as u64) as u8;
                } else {
                    *b = motif[i % motif_len];
                }
            }
        } else {
            for b in &mut text {
                *b = b'a' + (rng.next() % sigma as u64) as u8;
            }
        }
        let (ll, p) = bwt_encode(&text);
        let st = check_one_case(&ll, p, &mut ws, &mut out, case < 200);
        summary.random_cases += 1;
        summary.total_cells += st.cells_total;
        summary.marked_barrier_small += st.dup_marked_barrier_small;
        summary.marked_barrier_long += st.dup_marked_barrier_long;
        summary.other_live_small += st.dup_other_live_small;
        summary.other_live_long += st.dup_other_live_long;
        summary.len_fp_small += st.len_filter_fp_small;
        summary.len_fp_long += st.len_filter_fp_long;
        summary.len_ends_fp_small += st.len_ends_fp_small;
        summary.len_ends_fp_long += st.len_ends_fp_long;
        summary.len_split_fp_long += st.len_split_fp_long;
        if summary.marked_barrier_witness.is_none()
            && (st.dup_marked_barrier_small > 0 || st.dup_marked_barrier_long > 0)
        {
            summary.marked_barrier_witness = Some((ll, p));
        }
    }

    summary.total_cases = summary.binary_cases + summary.ternary_cases + summary.random_cases;

    // 4. Explicit constructive counterexamples W1, W2a, W2b, W3, W4!
    verify_witness_w1_weak_successor_filter();
    verify_witness_w2_mark_guards();
    verify_witness_w3_routing_unskippable();
    verify_witness_w4_write_owned_asymmetry();

    summary
}

/// W1: Constructive counterexample to trusting `len(S) == la + lb` (and even matching
/// first/last bytes) at the immediate bottom-order successor `S = b_next[bs]`.
fn verify_witness_w1_weak_successor_filter() {
    // Text `abac_adac` has two distinct 4-byte substrings `abac` and `adac` sharing
    // length, first byte `a`, and last byte `c`. Also check a tiny 6-byte binary/ternary
    // witness where `len(S) == la + lb` produces wrong decoded bytes if trusted!
    let text = b"abacadac";
    let (ll, p) = bwt_encode(text);
    let recs = records_from_column(&ll);
    let expected = direct_lf_invert(&ll, p);
    assert_eq!(expected, text);

    let mut ws = CellsWorkspace::new();
    ws.slots(ll.len(), &recs, p, true);
    let (word_bad, false_reuses) = induce_weak_len_only(&mut ws);
    assert!(
        false_reuses > 0,
        "W1 witness must trigger a length-only false reuse at S=b_next[bs]"
    );
    let mut out_bad = Vec::new();
    ws.write_owned_shared(word_bad, ll.len(), &mut out_bad);
    assert_ne!(
        out_bad, expected,
        "W1: length-only successor reuse must corrupt decoded bytes"
    );

    // Exact certificate (Arm C) reproduces the exact bytes!
    ws.slots(ll.len(), &recs, p, true);
    let rc = ws.induce_succ_generic::<true, false>(true);
    let mut out_ok = Vec::new();
    ws.write_owned_shared(rc.word, ll.len(), &mut out_ok);
    assert_eq!(out_ok, expected);

    // Also find and assert a minimal witness where `(len, first_byte, last_byte)` ALL match
    // at S = b_next[bs] on a false positive!
    let mut found_ends: Option<(String, u64, u64)> = None;
    'search: for n in 6..=12usize {
        for mask in 0..(1u32 << n) {
            let mut txt = vec![0u8; n];
            for (i, b) in txt.iter_mut().enumerate() {
                *b = b'a' + (((mask >> i) & 1) as u8);
            }
            let (ll2, p2) = bwt_encode(&txt);
            let blk2 = BlockInput {
                id: 0,
                n,
                p: p2,
                recs: records_from_column(&ll2),
                admitted: false,
            };
            let st2 = census_block(&blk2);
            if st2.len_ends_fp_small > 0 || st2.len_ends_fp_long > 0 {
                found_ends = Some((
                    String::from_utf8_lossy(&txt).into_owned(),
                    st2.len_ends_fp_small,
                    st2.len_ends_fp_long,
                ));
                break 'search;
            }
        }
    }
    let (txt_ends, ends_sm, ends_lg) = found_ends.expect(
        "W1-ends witness must exhibit a (len, first_byte, last_byte) false positive at S=b_next[bs]",
    );
    println!(
        "[W1 PASS] text={:?}: len-only successor reuse triggered {} false reuse(s) and corrupted output ({:?} != {:?}); minimal binary (len,first,last) FP witness {:?} has {} small + {} long FPs at S=b_next[bs]",
        String::from_utf8_lossy(text),
        false_reuses,
        String::from_utf8_lossy(&out_bad),
        String::from_utf8_lossy(&expected),
        txt_ends,
        ends_sm,
        ends_lg,
    );
}

/// Broken induction that trusts `desc_len(sw) == len` at `S = b_next[bs]` without verifying
/// bytes or children (used to prove W1).
fn induce_weak_len_only(ws: &mut CellsWorkspace) -> (u64, usize) {
    let rr = ws.letters;
    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
    let mut false_reuses = 0usize;

    'fresh: loop {
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let (mut fa, mut fb) = (sa, sb);

        if bs == sb {
            if desc_len(aw) & MARK != 0 {
                return (aw, false_reuses);
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let len = (la as u64) + (lb as u64);
            let marked = ((la | lb) & MARK) != 0;
            let small = len <= SMALL as u64;
            let mut reused = 0u64;
            if !marked {
                let succ = ws.b_next[bs as usize];
                if succ != NONE && succ != fb {
                    let s_ts = ws.bots[succ as usize].top;
                    let sw = ws.tops[s_ts as usize].word;
                    if desc_len(sw) == len as u32 {
                        // Weak rule: trust length match alone! Check if it's actually false.
                        if small {
                            let so = desc_off(sw) as usize;
                            let ao = desc_off(aw) as usize;
                            let bo = desc_off(bw) as usize;
                            if ws.arena[so..so + la as usize] != ws.arena[ao..ao + la as usize]
                                || ws.arena[so + la as usize..so + len as usize]
                                    != ws.arena[bo..bo + lb as usize]
                            {
                                false_reuses += 1;
                            }
                        }
                        reused = sw;
                    }
                }
            }
            let cw = if reused != 0 {
                reused
            } else if small {
                let len_u = len as usize;
                let la_u = la as usize;
                let lb_u = lb as usize;
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(len as u32, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                make_desc(len as u32, RULE_TAG + idx)
            };

            if ra == rb {
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                }
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
            } else {
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
            }
        }
    }
}

/// W2: Constructive counterexamples to omitting the `MARK` guard on `C` (W2a) or on `S` (W2b).
fn verify_witness_w2_mark_guards() {
    // Search tiny binary blocks for:
    // - W2a: a marked join `C` whose immediate bottom successor `S` is unmarked with the
    //   EXACT same byte string (reusing `S` drops MARK!).
    // - W2b: an unmarked join `C` whose immediate bottom successor `S` is MARKED with the
    //   EXACT same byte string (reusing `S` clones MARK!).
    let mut found_w2a: Option<(Vec<u8>, u32, String)> = None;
    let mut found_w2b: Option<(Vec<u8>, u32, String)> = None;

    for n in 4..=10usize {
        if found_w2a.is_some() && found_w2b.is_some() {
            break;
        }
        for mask in 0..(1u32 << n) {
            let mut text = vec![0u8; n];
            for (i, b) in text.iter_mut().enumerate() {
                *b = b'a' + (((mask >> i) & 1) as u8);
            }
            let (ll, p) = bwt_encode(&text);
            let recs = records_from_column(&ll);
            let mut ws = CellsWorkspace::new();
            ws.slots(n, &recs, p, true);
            let (hit_w2a, hit_w2b) = probe_mark_collisions(&mut ws);
            if found_w2a.is_none() && hit_w2a {
                found_w2a = Some((ll.clone(), p, String::from_utf8_lossy(&text).into_owned()));
            }
            if found_w2b.is_none() && hit_w2b {
                found_w2b = Some((ll.clone(), p, String::from_utf8_lossy(&text).into_owned()));
            }
            if found_w2a.is_some() && found_w2b.is_some() {
                break;
            }
        }
    }

    let (ll_a, p_a, txt_a) = found_w2a.expect("W2a witness must exist");
    let (ll_b, p_b, txt_b) = found_w2b.expect("W2b witness must exist");

    // Demonstrate W2a failure: omitting `!marked(C)` drops MARK -> induction exhausts all
    // letters without ever finding a marked closed cycle!
    let mut ws = CellsWorkspace::new();
    ws.slots(ll_a.len(), &records_from_column(&ll_a), p_a, true);
    let dropped_mark_closed = induce_drop_mark_on_c(&mut ws);
    assert!(
        !dropped_mark_closed,
        "W2a: reusing unmarked S for marked C must lose MARK and fail to find marked root"
    );

    // Demonstrate W2b failure: omitting `!marked(S)` clones MARK onto unmarked C -> either
    // spurious early termination or wrong decoded bytes!
    ws.slots(ll_b.len(), &records_from_column(&ll_b), p_b, true);
    let cloned_word = induce_clone_mark_from_s(&mut ws);
    let mut out_bad = Vec::new();
    ws.write_owned_shared(cloned_word, ll_b.len(), &mut out_bad);
    let expected_b = direct_lf_invert(&ll_b, p_b);
    assert_ne!(
        out_bad, expected_b,
        "W2b: reusing marked S for unmarked C must corrupt output"
    );

    println!(
        "[W2a PASS] text={txt_a:?} (p={p_a}): marked C has equal-byte unmarked S=b_next[bs]; omitting !marked(C) drops MARK and fails to close marked cycle"
    );
    println!(
        "[W2b PASS] text={txt_b:?} (p={p_b}): unmarked C has equal-byte MARKED S=b_next[bs]; omitting !marked(S) clones MARK and corrupts output ({:?} != {:?})",
        String::from_utf8_lossy(&out_bad),
        String::from_utf8_lossy(&expected_b),
    );
}

fn expand_word_bytes(ws: &CellsWorkspace, w: u64, out: &mut Vec<u8>) {
    if !is_rule(w) {
        let off = desc_off(w) as usize;
        let len = desc_raw_len(w) as usize;
        out.extend_from_slice(&ws.arena[off..off + len]);
    } else {
        let (a, b) = ws.rules[rule_idx(w)];
        expand_word_bytes(ws, a, out);
        expand_word_bytes(ws, b, out);
    }
}

fn probe_mark_collisions(ws: &mut CellsWorkspace) -> (bool, bool) {
    let rr = ws.letters;
    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
    let (mut hit_w2a, mut hit_w2b) = (false, false);
    let (mut buf_c, mut buf_s) = (Vec::new(), Vec::new());

    'fresh: loop {
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let (mut fa, mut fb) = (sa, sb);

        if bs == sb {
            if desc_len(aw) & MARK != 0 {
                return (hit_w2a, hit_w2b);
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let c_marked = ((la | lb) & MARK) != 0;
            let raw_len = (la & !MARK) + (lb & !MARK);
            let succ = ws.b_next[bs as usize];
            if succ != NONE && succ != fb {
                let s_ts = ws.bots[succ as usize].top;
                let sw = ws.tops[s_ts as usize].word;
                let s_marked = (desc_len(sw) & MARK) != 0;
                if desc_raw_len(sw) == raw_len && (c_marked ^ s_marked) {
                    buf_c.clear();
                    expand_word_bytes(ws, aw, &mut buf_c);
                    expand_word_bytes(ws, bw, &mut buf_c);
                    buf_s.clear();
                    expand_word_bytes(ws, sw, &mut buf_s);
                    if buf_c == buf_s {
                        if c_marked {
                            hit_w2a = true;
                        } else {
                            hit_w2b = true;
                        }
                    }
                }
            }

            let small = !c_marked && raw_len <= SMALL;
            let cw = if small {
                let len_u = raw_len as usize;
                let la_u = (la & !MARK) as usize;
                let lb_u = (lb & !MARK) as usize;
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(raw_len, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                let len_m = if c_marked { raw_len | MARK } else { raw_len };
                make_desc(len_m, RULE_TAG + idx)
            };

            if ra == rb {
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                }
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
            } else {
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
            }
        }
    }
}

/// Broken induction for W2a: reuses equal-byte unmarked `S` even when `C` is marked.
/// Returns `true` if a marked cycle ever closed, `false` if the mark was lost!
fn induce_drop_mark_on_c(ws: &mut CellsWorkspace) -> bool {
    let rr = ws.letters;
    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
    let (mut buf_c, mut buf_s) = (Vec::new(), Vec::new());

    'fresh: loop {
        if sa == NONE || sb == NONE {
            return false;
        }
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let (mut fa, mut fb) = (sa, sb);

        if bs == sb {
            if desc_len(aw) & MARK != 0 {
                return true;
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let c_marked = ((la | lb) & MARK) != 0;
            let raw_len = (la & !MARK) + (lb & !MARK);
            let mut reused = 0u64;
            let succ = ws.b_next[bs as usize];
            if succ != NONE && succ != fb {
                let s_ts = ws.bots[succ as usize].top;
                let sw = ws.tops[s_ts as usize].word;
                if (desc_len(sw) & MARK) == 0 && desc_raw_len(sw) == raw_len {
                    buf_c.clear();
                    expand_word_bytes(ws, aw, &mut buf_c);
                    expand_word_bytes(ws, bw, &mut buf_c);
                    buf_s.clear();
                    expand_word_bytes(ws, sw, &mut buf_s);
                    if buf_c == buf_s {
                        reused = sw; // BUG: drops MARK if c_marked!
                    }
                }
            }
            let small = !c_marked && raw_len <= SMALL;
            let cw = if reused != 0 {
                reused
            } else if small {
                let len_u = raw_len as usize;
                let la_u = (la & !MARK) as usize;
                let lb_u = (lb & !MARK) as usize;
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(raw_len, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                let len_m = if c_marked { raw_len | MARK } else { raw_len };
                make_desc(len_m, RULE_TAG + idx)
            };

            if ra == rb {
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                }
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
            } else {
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
            }
        }
    }
}

/// Broken induction for W2b: reuses equal-byte MARKED `S` for unmarked `C` (cloning MARK!).
fn induce_clone_mark_from_s(ws: &mut CellsWorkspace) -> u64 {
    let rr = ws.letters;
    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
    let (mut buf_c, mut buf_s) = (Vec::new(), Vec::new());

    'fresh: loop {
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let (mut fa, mut fb) = (sa, sb);

        if bs == sb {
            if desc_len(aw) & MARK != 0 {
                return aw;
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let c_marked = ((la | lb) & MARK) != 0;
            let raw_len = (la & !MARK) + (lb & !MARK);
            let mut reused = 0u64;
            if !c_marked {
                let succ = ws.b_next[bs as usize];
                if succ != NONE && succ != fb {
                    let s_ts = ws.bots[succ as usize].top;
                    let sw = ws.tops[s_ts as usize].word;
                    if desc_raw_len(sw) == raw_len {
                        buf_c.clear();
                        expand_word_bytes(ws, aw, &mut buf_c);
                        expand_word_bytes(ws, bw, &mut buf_c);
                        buf_s.clear();
                        expand_word_bytes(ws, sw, &mut buf_s);
                        if buf_c == buf_s {
                            reused = sw; // BUG: clones MARK when S is marked!
                        }
                    }
                }
            }
            let small = !c_marked && raw_len <= SMALL;
            let cw = if reused != 0 {
                reused
            } else if small {
                let len_u = raw_len as usize;
                let la_u = (la & !MARK) as usize;
                let lb_u = (lb & !MARK) as usize;
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(raw_len, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                let len_m = if c_marked { raw_len | MARK } else { raw_len };
                make_desc(len_m, RULE_TAG + idx)
            };

            if ra == rb {
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                }
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
            } else {
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
            }
        }
    }
}

/// W3: Even on an exact live-twin hit `C` adjacent in bottom order to `S = b_next[bs]`
/// with identical word AND identical width, skipping `C`'s slot routing (merging `C` into `S`
/// instead of placing `C` at its own top slot `ts`) corrupts the induced permutation and bytes.
fn verify_witness_w3_routing_unskippable() {
    let mut found: Option<(String, usize, usize, usize)> = None;
    'search: for n in 6..=12usize {
        for mask in 0..(1u32 << n) {
            let mut txt = vec![0u8; n];
            for (i, b) in txt.iter_mut().enumerate() {
                *b = b'a' + (((mask >> i) & 1) as u8);
            }
            let (ll, p) = bwt_encode(&txt);
            let recs = records_from_column(&ll);
            let expected = direct_lf_invert(&ll, p);
            if expected != txt {
                continue;
            }
            let mut ws = CellsWorkspace::new();
            ws.slots(n, &recs, p, true);
            let (hits, bad_word) = test_skip_routing_on_twin(&mut ws);
            if hits > 0 {
                let mut out_bad = Vec::new();
                ws.write_owned_shared(bad_word, n, &mut out_bad);
                if out_bad != expected {
                    found = Some((
                        String::from_utf8_lossy(&txt).into_owned(),
                        hits,
                        n,
                        desc_raw_len(bad_word) as usize,
                    ));
                    break 'search;
                }
            }
        }
    }
    let (txt, hits, n, bad_p) = found.expect(
        "W3 witness must have an exact bottom-adjacent twin with distinct top slot whose routing skip corrupts output",
    );
    println!(
        "[W3 PASS] text={txt:?} (n={n}): exact bottom-adjacent twin hit has non-adjacent top slot ({hits} hit); skipping C's top-slot routing by absorbing C into S corrupts output (closed period {n} -> {bad_p})"
    );
}

/// Absorb the first exact bottom-adjacent unmarked twin's width into `S` (skipping `C`'s
/// separate top-slot routing and dropping `C`'s bottom slot) to prove routing is mandatory.
fn test_skip_routing_on_twin(ws: &mut CellsWorkspace) -> (usize, u64) {
    let rr = ws.letters;
    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
    let mut separated_hits = 0usize;
    let mut skipped_once = false;

    'fresh: loop {
        if sa == NONE || sb == NONE {
            return (separated_hits, 0);
        }
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let (mut fa, mut fb) = (sa, sb);

        if bs == sb {
            if desc_len(aw) & MARK != 0 {
                return (separated_hits, aw);
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let marked = ((la | lb) & MARK) != 0;
            let raw_len = (la & !MARK) + (lb & !MARK);
            let small = !marked && raw_len <= SMALL;

            let mut exact_twin_slot = NONE;
            if small {
                let succ = ws.b_next[bs as usize];
                if succ != NONE && succ != fb {
                    let s_ts = ws.bots[succ as usize].top;
                    let sw = ws.tops[s_ts as usize].word;
                    if desc_len(sw) == raw_len {
                        let so = desc_off(sw) as usize;
                        let ao = desc_off(aw) as usize;
                        let bo = desc_off(bw) as usize;
                        let la_u = la as usize;
                        let lb_u = lb as usize;
                        if ws.arena[so..so + la_u] == ws.arena[ao..ao + la_u]
                            && ws.arena[so + la_u..so + la_u + lb_u] == ws.arena[bo..bo + lb_u]
                        {
                            exact_twin_slot = succ;
                        }
                    }
                }
            }

            if exact_twin_slot != NONE && !skipped_once && ra == rb {
                let s_ts = ws.bots[exact_twin_slot as usize].top;
                // Verify S and C are NOT adjacent in the top order:
                if ws.tops[ts as usize].prev != s_ts && ws.tops[s_ts as usize].prev != ts {
                    separated_hits += 1;
                    skipped_once = true;
                    // WRONG shortcut: absorb C's width `ra` into S and unlink C (`ts`/`bs`)!
                    ws.tops[s_ts as usize].rem += ra;
                    // Remove `bs` from bottom list and `ts` from top list:
                    let p_b = ws.bots[bs as usize].prev;
                    let n_b = ws.b_next[bs as usize];
                    if p_b != NONE {
                        ws.b_next[p_b as usize] = n_b;
                    }
                    if n_b != NONE {
                        ws.bots[n_b as usize].prev = p_b;
                    }
                    if nb != NONE {
                        ws.b_next[nb as usize] = NONE;
                    }
                    // Also skip updating `ts` (leave `ts` zero-width by removing it from top chain):
                    // find whoever points to `ts` from `na` downward (small block)
                    let mut cur = na;
                    while cur != NONE {
                        if ws.tops[cur as usize].prev == ts {
                            ws.tops[cur as usize].prev = ws.tops[ts as usize].prev;
                            break;
                        }
                        cur = ws.tops[cur as usize].prev;
                    }
                    sa = na;
                    sb = if nb == bs { p_b } else { nb };
                    continue 'fresh;
                }
            }

            let cw = if exact_twin_slot != NONE {
                let s_ts = ws.bots[exact_twin_slot as usize].top;
                ws.tops[s_ts as usize].word
            } else if small {
                let len_u = raw_len as usize;
                let la_u = la as usize;
                let lb_u = lb as usize;
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(raw_len, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                let len_m = if marked { raw_len | MARK } else { raw_len };
                make_desc(len_m, RULE_TAG + idx)
            };

            if ra == rb {
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                }
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
            } else {
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
            }
        }
    }
}

/// W4: Constructive witness of `write_owned` compatibility asymmetry:
/// Arm B (`<=16B` inline successor reuse) passes unmodified `write_owned` byte-exact,
/// while Arm C (`>16B` rule successor reuse) corrupts output under unmodified `write_owned`
/// and passes `write_owned_shared` byte-exact.
fn verify_witness_w4_write_owned_asymmetry() {
    let mut rng = Rng(0x0004_D411_C0DE_7777);
    let mut found: Option<(usize, usize, usize, usize, String)> = None;
    for trial in 0..4000usize {
        let mlen = 17 + (trial % 8); // >16B motif
        let mut motif = vec![0u8; mlen];
        for b in &mut motif {
            *b = b'a' + (rng.next() % 4) as u8;
        }
        // Build `sep0 + motif + sep1 + motif + sep2 + motif + sep3` using overlapping
        // alphabet so the shared >16B rule is referenced in non-consecutive parents.
        let mut text = Vec::new();
        for k in 0..4usize {
            let slen = 3 + (rng.next() % 10) as usize;
            for _ in 0..slen {
                text.push(b'a' + (rng.next() % 4) as u8);
            }
            if k < 3 {
                text.extend_from_slice(&motif);
            }
        }
        let (ll, p) = bwt_encode(&text);
        let recs = records_from_column(&ll);
        let expected = direct_lf_invert(&ll, p);
        if expected != text {
            continue;
        }
        let mut ws = CellsWorkspace::new();

        // Arm B + unmodified write_owned
        ws.slots(ll.len(), &recs, p, true);
        let rb = ws.induce_inline_succ();
        let mut out_b = Vec::new();
        let wb = ws.write_owned(rb.word, ll.len(), &mut out_b);
        if !wb.used_owned || out_b != expected {
            continue;
        }

        // Arm C + unmodified write_owned
        ws.slots(ll.len(), &recs, p, true);
        let rc = ws.induce_succ_generic::<true, false>(false);
        if rc.rules_created >= rb.rules_created {
            continue;
        }
        let mut out_c_old = Vec::new();
        let wc_old = ws.write_owned(rc.word, ll.len(), &mut out_c_old);
        if !wc_old.used_owned || out_c_old == expected {
            continue;
        }

        // Arm C + sharing-aware write_owned_shared MUST pass byte-exact!
        ws.slots(ll.len(), &recs, p, true);
        let rc2 = ws.induce_succ_generic::<true, false>(true);
        let mut out_c_new = Vec::new();
        let wc_new = ws.write_owned_shared(rc2.word, ll.len(), &mut out_c_new);
        assert!(wc_new.used_owned);
        assert_eq!(out_c_new, expected);

        found = Some((
            ll.len(),
            rb.rules_created,
            rc2.rules_created,
            wc_new.deferred_copies,
            String::from_utf8_lossy(&text).into_owned(),
        ));
        break;
    }

    let (n, rules_b, rules_c, copies_c, txt) = found.expect(
        "W4: must find full-period witness where Arm C (>16B sharing) breaks unmodified write_owned while Arm B and write_owned_shared pass",
    );
    println!(
        "[W4 PASS] n={n} full-period witness (text={txt:?}): Arm B (<=16B reuse, {rules_b} rules) passes unmodified write_owned; Arm C (>16B reuse, {rules_c} rules) CORRUPTS unmodified write_owned and passes write_owned_shared ({copies_c} deferred copies)"
    );
}
