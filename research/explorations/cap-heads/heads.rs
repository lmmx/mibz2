// Injected in a scratch copy only. No record stream from a user-facing API.
use crate::{bits, block, cells, open, runs, Kernels};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Counts {
    m: u32,
    s: usize,
}

fn local(records: &[u16], compare: bool) -> Counts {
    let mut sum = Counts::default();
    for (i, &r) in records.iter().enumerate() {
        let w = u32::from(r & 255);
        let head = !compare || i == 0 || (r ^ records[i - 1]) >> 8 != 0;
        sum.m += w * u32::from(head && w <= 16);
        sum.s += usize::from(head && w > 16);
    }
    sum
}

// None delegates to the original predicate. No p lookup on decided records.
fn decide(c: Counts, cap: open::Cap, exact: bool) -> Option<bool> {
    if c.m < cap.m && c.s < cap.strips {
        Some(true)
    } else if exact && (c.m > cap.m || c.s > cap.strips) {
        Some(false)
    } else {
        None
    }
}

// Independent coalescing oracle, counting the actual contribution of the mark.
fn marked(rs: &[u16], p: u32) -> (Counts, u32) {
    let (mut c, mut pos, mut singleton) = (Counts::default(), 0, 0);
    for run in rs.chunk_by(|x, y| x >> 8 == y >> 8) {
        let w = run.iter().map(|r| u32::from(r & 255)).sum::<u32>();
        singleton += u32::from(w == 1);
        if w <= 16 {
            c.m += w;
        } else {
            let hit = (pos..pos + w).contains(&p);
            c.m += u32::from(hit);
            c.s += 1 + usize::from(hit && pos < p && p + 1 < pos + w);
        }
        pos += w;
    }
    (c, singleton)
}

fn check(rs: &[u16], p: u32, cap: open::Cap, trusted: bool) -> (bool, bool, bool, usize) {
    let want = open::within_cap(rs, p, 16, cap);
    let (ok, scanned) = within_cap_counted(rs, p, 16, cap);
    assert_eq!(want, ok);
    let a = trusted
        .then(|| decide(local(rs, true), cap, true))
        .flatten();
    let b = trusted
        .then(|| decide(local(rs, false), cap, false))
        .flatten();
    for got in [a, b] {
        assert_eq!(
            got.unwrap_or_else(|| open::within_cap(rs, p, 16, cap)),
            want
        );
    }
    (want, a.is_none(), b.is_none(), scanned)
}

pub fn boundary() {
    // Continuations ending in every possible record size and both limits at equality.
    for w in 1..=382u32 {
        let mut rs = vec![257];
        rs.extend(std::iter::repeat_n(127, ((w - 1) / 127) as usize));
        rs.push(((w - 1) % 127 + 1) as u16);
        rs.push(272);
        for p in [0, 1, 2, w, w + 1] {
            let (actual, _) = marked(&rs, p);
            let base = local(&rs, true);
            for m in [base.m - 1, base.m, base.m + 1] {
                for strips in [0, 1, 2] {
                    let cap = open::Cap { m, strips };
                    assert_eq!(
                        check(&rs, p, cap, true).0,
                        actual.m <= m && actual.s <= strips
                    );
                }
            }
        }
    }
    // witness.py checks both columns by inverse and forward BWT.
    let cap = open::OpenCells::cap(8, 50, 5).unwrap();
    assert_eq!(cap.m, 13);
    for (rs, accepted) in [
        ([513, 1, 257, 513, 257, 7, 293, 1], true),
        ([257, 1, 257, 1, 513, 293, 513, 7], false),
    ] {
        assert_eq!(local(&rs, true), Counts { m: 13, s: 1 });
        let (want, fallback, _, _) = check(&rs, 5, cap, true);
        assert_eq!(want, accepted);
        assert!(fallback);
    }
    // Adjacent equal bytes without a 127 predecessor break the head invariant.
    let cap = open::Cap { m: 2, strips: 1 };
    assert_eq!(decide(local(&[1, 2], true), cap, true), Some(true));
    assert!(!check(&[1, 2], 0, cap, false).0);
}
