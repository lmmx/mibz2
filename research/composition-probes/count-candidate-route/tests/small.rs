//! The sparse acquisition against the full reference walk on every primitive word over two
//! symbols through length 13 and three through length 8 (the reference C++ test's ranges),
//! plus seeded long-run words, with the symbols drawn from {0, 1, 2} so counts 0, 1 and 2
//! (unit and non-unit weights) all occur.

use count_candidate_route::{
    acquire, psi_table, reference, runs_from_column, Index, PsiTable, Run,
};

fn bwt(text: &[u8]) -> Option<(Vec<u8>, u32)> {
    let n = text.len();
    let mut rot: Vec<usize> = (0..n).collect();
    rot.sort_by(|&a, &b| {
        (0..n)
            .map(|k| text[(a + k) % n])
            .cmp((0..n).map(|k| text[(b + k) % n]))
    });
    for w in rot.windows(2) {
        if (0..n).all(|k| text[(w[0] + k) % n] == text[(w[1] + k) % n]) {
            return None; // not primitive
        }
    }
    let ll = rot.iter().map(|&s| text[(s + n - 1) % n]).collect();
    let primary = rot.iter().position(|&s| s == 0).unwrap() as u32;
    Some((ll, primary))
}

fn brute_extra_gaps(ll: &[u8], edges: &[(u32, u8)]) -> u64 {
    if ll.is_empty() {
        return 0;
    }
    let edge_set: std::collections::HashSet<u32> = edges.iter().map(|&(r, _)| r).collect();
    let r = 1 + ll.windows(2).filter(|w| w[0] != w[1]).count();
    let weighted: Vec<(u8, u8)> = ll
        .iter()
        .enumerate()
        .map(|(i, &b)| (b, if edge_set.contains(&(i as u32)) { b } else { 1 }))
        .collect();
    let r_hat = 1 + weighted.windows(2).filter(|w| w[0] != w[1]).count();
    (r_hat - r) as u64
}

fn check(text: &[u8]) -> Option<bool> {
    let (ll, primary) = bwt(text)?;
    let mut runs: Vec<Run> = Vec::new();
    runs_from_column(&ll, &mut runs);
    let ix = Index::build(&runs, ll.len() as u32, primary);
    let (bytes, exact) = reference(&ix).expect("one orbit");
    assert_eq!(bytes, text, "reference walk");
    let rep = acquire(&ix, &mut Vec::new()).expect("acquire");
    assert_eq!(rep.count_edges, exact, "text {text:?}");
    assert_eq!(
        rep.extra_gaps,
        brute_extra_gaps(&ll, &exact),
        "extra_gaps, text {text:?}"
    );
    let mut tt = Vec::new();
    let first = psi_table(&ll, &mut tt);
    let tab = PsiTable {
        tt: &tt,
        first,
        primary,
    };
    let rep_t = acquire(&tab, &mut Vec::new()).expect("acquire over the table");
    assert_eq!(rep_t, rep, "table arm, text {text:?}");
    Some(rep.links > 0)
}

fn words(alpha: u8, len: usize, f: &mut impl FnMut(&[u8])) {
    let mut w = vec![0u8; len];
    loop {
        f(&w);
        let mut i = len;
        loop {
            if i == 0 {
                return;
            }
            i -= 1;
            w[i] += 1;
            if w[i] < alpha {
                break;
            }
            w[i] = 0;
        }
    }
}

#[test]
fn exhaustive_small() {
    let (mut cases, mut linked) = (0u64, 0u64);
    for len in 1..=13 {
        words(2, len, &mut |w| {
            if let Some(l) = check(w) {
                cases += 1;
                linked += l as u64;
            }
        });
    }
    for len in 1..=8 {
        words(3, len, &mut |w| {
            if let Some(l) = check(w) {
                cases += 1;
                linked += l as u64;
            }
        });
    }
    eprintln!("{cases} primitive words, {linked} with links");
    assert!(linked > 0);
}

#[test]
fn seeded_long_runs() {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let mut done = 0;
    while done < 1000 {
        let mut text = Vec::new();
        let pieces = 1 + next() % 12;
        for _ in 0..pieces {
            let b = (next() % 3) as u8;
            let len = 1 + (next() % 12) as usize;
            text.extend(std::iter::repeat(b).take(len));
        }
        if check(&text).is_some() {
            done += 1;
        }
    }
}

#[test]
fn adversarial_edge_cases() {
    // Chained cross-byte runs where a count byte matches the following literals, count == sym,
    // 0/255 counts, and cyclic wraparounds around the primary boundary.
    let cases: &[&[u8]] = &[
        &[0, 0, 0, 0, 1, 1, 1, 1, 2],
        &[0, 0, 0, 0, 1, 1, 1, 1, 1, 2],
        &[0, 0, 0, 0, 0, 1],
        &[1, 1, 1, 1, 1, 2],
        &[2, 2, 2, 2, 255, 2, 2, 2, 2, 0, 3],
        &[5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 0],
        &[0, 0, 9, 0, 0],
        &[1, 0, 0, 0, 0],
        &[0, 0, 0, 0, 1],
        &[0],
    ];
    for text in cases {
        assert!(check(text).is_some(), "expected primitive word {text:?}");
    }

    // Empty block
    let mut runs0 = Vec::new();
    runs_from_column(&[], &mut runs0);
    let ix0 = Index::build(&runs0, 0, 0);
    let rep0 = acquire(&ix0, &mut Vec::new()).expect("empty block");
    assert_eq!(rep0.counts, 0);
    assert_eq!(rep0.extra_gaps, 0);

    // Non-primitive valid bzip2 RLE1 block (four zero bytes encode as five zeros, 5 LF orbits):
    // row-coordinate acquisition assumes a single LF orbit and rejects this self-linked cycle.
    let ll = vec![0u8; 5];
    let mut runs = Vec::new();
    runs_from_column(&ll, &mut runs);
    let ix = Index::build(&runs, 5, 0);
    assert!(reference(&ix).is_none());
    assert!(matches!(
        acquire(&ix, &mut Vec::new()),
        Err(count_candidate_route::Fault::CandidateCycle)
    ));
}
