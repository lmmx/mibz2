//! E11. Free per-row selection from each class of uniform whole-band pairs.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod specimen;
use specimen::{blocks, Block};
use std::path::Path;
fn count(b: &Block) -> [usize; 12] {
    let mut pred = vec![b.m; b.m];
    let mut path = Vec::with_capacity(b.m);
    let mut pin = vec![false; b.m];
    let mut answer = Vec::with_capacity(b.end);
    for i in 0..96 {
        pin[(b.root + i * b.m / 96) % b.m] = true;
    }
    let mut p = b.root;
    for _ in 0..b.m {
        path.push(p);
        answer.extend_from_slice(b.word(b.code(p)));
        let next = b.target(p);
        assert_eq!(std::mem::replace(&mut pred[next], p), b.m);
        p = next;
    }
    assert_eq!((p, answer.len()), (b.root, b.end));
    let mut allowed = vec![0u8; b.m];
    let mut totals = [b.m, b.bands.len(), 0, 0, 0, 0, 0, 0, 0, 0, 0, b.end];
    for &(start, width, _) in &b.bands {
        let band = start..start + width;
        if !band.clone().all(|x| b.code(x) == b.code(start)) {
            continue;
        }
        if band
            .clone()
            .all(|x| b.code(b.target(x)) == b.code(b.target(start)))
        {
            totals[2] += width;
            for x in band.clone() {
                allowed[x] |= 1;
            }
        }
        if band.clone().all(|x| b.code(pred[x]) == b.code(pred[start])) {
            totals[3] += width;
            for y in band {
                allowed[pred[y]] |= 2;
            }
        }
    }
    for (x, v) in allowed.iter_mut().enumerate() {
        let y = b.target(x);
        totals[4] += (*v == 2) as usize;
        if pin[y] || b.word(b.code(x)).len() + b.word(b.code(y)).len() > 16 {
            *v = 0;
        }
    }
    for flag in 1..=3 {
        let can = |x: usize| allowed[x] & flag != 0;
        // Prefix optimum for a path of k vertices, zero edge into the first pin.
        let (mut prev, mut now) = (0usize, 0usize);
        for w in path.windows(2) {
            let take = prev + can(w[0]) as usize;
            (prev, now) = (now, now.max(take));
        }
        let mut next: Vec<_> = (0..b.m).map(|x| b.target(x)).collect();
        let mut shifted = vec![b.m; b.m];
        let (mut chosen, mut i) = (0, 0);
        while i < b.m {
            let x = path[i];
            if can(x) {
                assert!(i + 1 < b.m);
                let y = path[i + 1];
                assert_eq!(b.target(x), y);
                assert!(!pin[y]);
                shifted[x] = y;
                next[x] = b.target(y);
                i += 1;
                chosen += 1;
            }
            i += 1;
        }
        assert_eq!(chosen, now);
        let (mut cur, mut at, mut pins) = (b.root, 0, 0);
        let mut seen = vec![false; b.m];
        for _ in 0..b.m - chosen {
            assert!(!std::mem::replace(&mut seen[cur], true));
            pins += pin[cur] as usize;
            let a = b.word(b.code(cur));
            let y = shifted[cur];
            if y == b.m {
                assert_eq!(a, &answer[at..at + a.len()]);
                at += a.len();
            } else {
                assert!(!std::mem::replace(&mut seen[y], true));
                let c = b.word(b.code(y));
                let mut slot = [0u8; 16];
                let w = a.len() + c.len();
                slot[..a.len()].copy_from_slice(a);
                slot[a.len()..w].copy_from_slice(c);
                assert_eq!(&slot[..w], &answer[at..at + w]);
                at += w;
            }
            cur = next[cur];
        }
        assert_eq!((cur, pins, at), (b.root, 96, b.end));
        assert!(seen.into_iter().all(|v| v));
        totals[4 + flag as usize] = allowed.iter().filter(|&&v| v & flag != 0).count();
        totals[7 + flag as usize] = chosen;
    }
    totals
}
fn main() {
    println!("m bands forward backward new eligible_f eligible_b eligible_u matched_f matched_b matched_u bytes");
    for b in blocks(Path::new(&std::env::args().nth(1).unwrap())) {
        println!("{}", count(&b).map(|n| n.to_string()).join(" "));
    }
}
