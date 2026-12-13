// The elimination's spirals (`endpoint.rs`, `eliminate::<true>`) and the width certificate
// that leaves them out (`CERTIFIED_WIDTH`): the contracted loop's lists, widths and words are
// the plain loop's, step for step, and its output the plain inverse's.
use super::b5::{plain, runs_column, Lcg};
use super::endpoint::CERTIFIED_WIDTH;
use super::*;

/// A construction's output, counts, bands (end, delta, code), spelling and word offsets
type Built = (Vec<u8>, Counts, Vec<(u32, u32, u32)>, Vec<u8>, Vec<u32>);

/// The construction of column `l` at row `p` with the spirals contracted (`Some(true)`), the
/// plain loop (`Some(false)`), or as the certificate decides (`None`): its output, counts,
/// bands and spelled words
fn construct(k: &mut Kernel, l: &[u8], p: u32, spirals: Option<bool>) -> Built {
    let r = Runs::of_column(l);
    k.endpoint.spirals = spirals;
    let mut out = vec![0xC3; l.len() / 2];
    let s = k.run::<true, true>(r.records(), l.len(), p, LIMIT, &mut out);
    k.endpoint.spirals = None;
    let bands = k
        .bands
        .iter()
        .map(|b| (b.end(), b.dst(), b.code()))
        .collect();
    let mut words = Vec::new();
    let mut ends = Vec::new();
    for (i, &len) in k.lens[256..].iter().enumerate() {
        if len == LONG {
            words.extend_from_slice(long_word(&k.inline16[256 + i], &k.spelling));
        } else {
            words.extend_from_slice(&k.inline16[256 + i][..usize::from(len)]);
        }
        ends.push(words.len() as u32);
    }
    (out, s, bands, words, ends)
}

/// Both loops on `l` at `p`: the same bands, words and steps, and the plain inverse's output;
/// the contracted loop's rules, which it returns with the plain loop's
fn both(k: &mut Kernel, l: &[u8], p: u32) -> (usize, usize) {
    let want = plain(l, p);
    let (o1, s1, b1, w1, f1) = construct(k, l, p, Some(false));
    let (o2, s2, b2, w2, f2) = construct(k, l, p, Some(true));
    assert!(o1 == want && o2 == want, "n {}, row {p}", l.len());
    assert!(!s1.spirals && s2.spirals);
    assert!(b1 == b2, "the bands, n {}, row {p}", l.len());
    assert!(w1 == w2 && f1 == f2, "the words, n {}, row {p}", l.len());
    assert_eq!(s1.steps, s2.steps);
    assert_eq!(
        (s1.words, s1.traced, s1.longest),
        (s2.words, s2.traced, s2.longest)
    );
    assert!(s2.rules <= s1.rules);
    (s2.rules, s1.rules)
}

/// The cycle's two spirals, a run of one row against a run of the rest (`1 0^(n-1)` and
/// `1^(n-1) 0`), and two- and three-run columns of every shape around them: the contracted
/// loop's steps are the plain loop's, in a handful of rules where the plain loop makes one a
/// step
#[test]
#[cfg_attr(
    feature = "out-scratch-flat",
    ignore = "white-box: the stock construction's spiral contraction, not on the out-scratch-flat path \
              (its outputs: out_scratch_flat_exact_on_spiral_and_arbitrary_columns)"
)]
fn spiral_columns_contract_exactly() {
    let mut k = Kernel::default();
    let n = 300_000;
    let mut one_zeros = vec![0u8; n];
    one_zeros[0] = 1;
    let mut ones_zero = vec![1u8; n];
    ones_zero[n - 1] = 0;
    for l in [&one_zeros, &ones_zero] {
        for p in [0, 1, n as u32 / 2, n as u32 - 1] {
            let (rules, plain_rules) = both(&mut k, l, p);
            assert!(
                rules < 200 && plain_rules > 100_000,
                "{rules} against {plain_rules}"
            );
        }
    }
    for (a, b, c) in [
        (1usize, 1usize, 0usize),
        (17, 1, 0),
        (1, 17, 0),
        (34, 17, 0),
        (89, 55, 0),
        (1000, 3, 0),
        (3, 1000, 0),
        (17, 1000, 17),
        (1000, 1, 1000),
        (5, 99_999, 3),
        (99_999, 18, 7),
        (65_537, 2, 65_535),
    ] {
        let mut l = vec![0u8; a];
        l.extend(std::iter::repeat_n(1, b));
        l.extend(std::iter::repeat_n(2, c));
        let n = l.len() as u32;
        for p in [0, a as u32 - 1, n / 2, n - 1] {
            both(&mut k, &l, p);
        }
    }
}

/// Arbitrary columns, as `b5`'s, through one kernel alternating the loops: the same bands
/// and words
#[test]
#[cfg_attr(
    feature = "out-scratch-flat",
    ignore = "white-box: the stock construction's spiral contraction, not on the out-scratch-flat path \
              (its outputs: out_scratch_flat_exact_on_spiral_and_arbitrary_columns)"
)]
fn spirals_on_arbitrary_columns() {
    let mut g = Lcg(0x7370_6972);
    let mut k = Kernel::default();
    let mut fewer = 0;
    for &n in &[64usize, 129, 1000, 4097, 70_000] {
        for &alphabet in &[1u32, 2, 3, 17, 256] {
            for &mean in &[1u32, 3, 16, 17, 64, 400, 5000] {
                let l = runs_column(&mut g, n, alphabet, mean);
                for p in [0, n as u32 - 1, g.below(n as u32)] {
                    let (rules, plain_rules) = both(&mut k, &l, p);
                    fewer += usize::from(rules < plain_rules);
                }
            }
        }
    }
    assert!(fewer > 20, "{fewer} columns with a spiral contracted");
}

/// Every binary column through 11 rows and every ternary one through 6, at every row: the
/// contracted loop is the plain loop
#[test]
#[cfg_attr(
    feature = "out-scratch-flat",
    ignore = "white-box: the stock construction's spiral contraction, not on the out-scratch-flat path \
              (its outputs: out_scratch_flat_exact_on_spiral_and_arbitrary_columns)"
)]
fn spirals_on_every_small_column() {
    let mut k = Kernel::default();
    for (base, len) in [(2usize, 11usize), (3, 6)] {
        for n in 1..=len {
            for mut z in 0..base.pow(n as u32) {
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let c = z % base;
                        z /= base;
                        c as u8
                    })
                    .collect();
                for p in 0..n as u32 {
                    both(&mut k, &l, p);
                }
            }
        }
    }
}

/// The certificate: a block whose widest node is `CERTIFIED_WIDTH` rows runs the plain loop,
/// one a row wider the contracted one (a thick run of that many rows and one thin row, the
/// marked row; its gaps are a row wide)
#[test]
fn width_certificate_edge() {
    let mut k = Kernel::default();
    for (w, spirals) in [(CERTIFIED_WIDTH, false), (CERTIFIED_WIDTH + 1, true)] {
        let mut l = vec![0u8; w as usize];
        l.push(1);
        for p in [0, w / 2, w] {
            let (out, s, ..) = construct(&mut k, &l, p, None);
            assert!(out == plain(&l, p));
            // (the marked row inside the run cuts it: a row narrower on either side)
            assert_eq!(s.spirals, spirals && p == w, "widest {w}, row {p}");
        }
    }
    // the gaps count too: one thin row between two thick runs of a byte each, and a gap of
    // retained rows wider than the line on the image side
    let mut l: Vec<u8> = (0..CERTIFIED_WIDTH + 1).map(|i| (i % 2) as u8).collect();
    l.extend(std::iter::repeat_n(2, 40));
    let (out, s, ..) = construct(&mut k, &l, 3, None);
    assert!(out == plain(&l, 3));
    assert!(s.spirals, "a gap of {} rows", CERTIFIED_WIDTH + 1);
}

/// With `out-scratch-flat`, the columns of the three tests above (the cycle's two spirals and
/// the two- and three-run shapes around them, `b5`'s arbitrary columns, and every small binary
/// and ternary column at every row) decode exactly as the plain inverse through the out-scratch
/// flat construction or its inside-Open fallback
#[cfg(feature = "out-scratch-flat")]
#[test]
fn out_scratch_flat_exact_on_spiral_and_arbitrary_columns() {
    let mut k = Kernel::default();
    let mut check = |l: &[u8], p: u32| {
        let (o, ..) = construct(&mut k, l, p, None);
        assert!(o == plain(l, p), "n {}, row {p}", l.len());
    };
    let n = 300_000;
    let mut one_zeros = vec![0u8; n];
    one_zeros[0] = 1;
    let mut ones_zero = vec![1u8; n];
    ones_zero[n - 1] = 0;
    for l in [&one_zeros, &ones_zero] {
        for p in [0, 1, n as u32 / 2, n as u32 - 1] {
            check(l, p);
        }
    }
    for (a, b, c) in [
        (1usize, 1usize, 0usize),
        (17, 1, 0),
        (34, 17, 0),
        (1000, 3, 0),
        (17, 1000, 17),
        (5, 99_999, 3),
        (65_537, 2, 65_535),
    ] {
        let mut l = vec![0u8; a];
        l.extend(std::iter::repeat_n(1, b));
        l.extend(std::iter::repeat_n(2, c));
        let n = l.len() as u32;
        for p in [0, a as u32 - 1, n / 2, n - 1] {
            check(&l, p);
        }
    }
    let mut g = Lcg(0x7370_6972);
    for &n in &[64usize, 129, 1000, 4097, 70_000] {
        for &alphabet in &[1u32, 2, 3, 17, 256] {
            for &mean in &[1u32, 3, 16, 17, 64, 400, 5000] {
                let l = runs_column(&mut g, n, alphabet, mean);
                for p in [0, n as u32 - 1, g.below(n as u32)] {
                    check(&l, p);
                }
            }
        }
    }
    for (base, len) in [(2usize, 11usize), (3, 6)] {
        for n in 1..=len {
            for mut z in 0..base.pow(n as u32) {
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let c = z % base;
                        z /= base;
                        c as u8
                    })
                    .collect();
                for p in 0..n as u32 {
                    check(&l, p);
                }
            }
        }
    }
}

/// The BWT column of `t` (rotations sorted by prefix doubling) and the row of rotation 0
fn bwt(t: &[u8]) -> (Vec<u8>, u32) {
    let n = t.len();
    let mut rank: Vec<u32> = t.iter().map(|&b| u32::from(b)).collect();
    let mut sa: Vec<usize> = (0..n).collect();
    let mut k = 1;
    loop {
        let key = |i: usize| (rank[i], rank[(i + k) % n]);
        sa.sort_by_key(|&i| key(i));
        let mut next = vec![0u32; n];
        for w in 1..n {
            next[sa[w]] = next[sa[w - 1]] + u32::from(key(sa[w]) != key(sa[w - 1]));
        }
        rank = next;
        if rank[sa[n - 1]] as usize == n - 1 || k >= n {
            break;
        }
        k *= 2;
    }
    let l = sa.iter().map(|&i| t[(i + n - 1) % n]).collect();
    let orig = sa.iter().position(|&i| i == 0).unwrap() as u32;
    (l, orig)
}

/// A valid column whose LF permutation has cycles made only of thick rows, off the marked row's
/// cycle (PR #3237's review): the BWT of word-salad text, with `k` copies of a byte inserted where
/// LF maps each onto itself. The plain inverse (as libbzip2) follows the marked cycle and repeats
/// it to `n`; every construction and walk, the out-tail tour's included, must give the same bytes
#[test]
fn off_cycle_thick_strip_is_exact() {
    let mut g = Lcg(0x6f66_6663);
    for (vocab, k) in [(20u32, 1000usize), (40, 1000), (12, 64)] {
        let words: Vec<Vec<u8>> = (0..vocab)
            .map(|_| {
                let len = 3 + g.below(7) as usize;
                (0..len).map(|_| b'a' + g.below(26) as u8).collect()
            })
            .collect();
        let mut t = Vec::new();
        while t.len() < 200_000 {
            t.extend_from_slice(&words[g.below(vocab) as usize]);
            t.push(b' ');
        }
        t.truncate(200_000);
        let (l, orig) = bwt(&t);
        let c = 0x60u8;
        let at = l.iter().filter(|&&b| b < c).count();
        let mut col = l[..at].to_vec();
        col.extend(std::iter::repeat_n(c, k));
        col.extend_from_slice(&l[at..]);
        let p = if (orig as usize) < at {
            orig
        } else {
            orig + k as u32
        };
        let want = plain(&col, p);
        let r = Runs::of_column(&col);
        let mut kernel = Kernel::default();
        let mut out = Vec::new();
        kernel.run::<true, true>(r.records(), col.len(), p, LIMIT, &mut out);
        assert!(out == want, "vocabulary {vocab}, {k} off-cycle rows");
    }
}
