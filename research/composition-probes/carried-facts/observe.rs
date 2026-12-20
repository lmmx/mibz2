//! Included in the pinned open module. Reconstruct the low-16 queue independently
//! and require every actual destination edge and every chased page to agree.
use super::*;
pub(super) fn capture(k: &Kernel, sr: &crate::runs::split16::SplitRuns, bits: u32) {
    let m = sr.m as usize;
    assert!(k.predecessor.is_none() && k.extra.is_empty());
    let raw = sr.thin_runs.iter().map(|&x| x as usize).collect::<Vec<_>>();
    crate::facts::observe(4, &raw);
    let mut by_byte: Vec<Vec<usize>> = (0..256).map(|_| vec![]).collect();
    let mut index = 0;
    for r in raw {
        let w = r & 255;
        for i in 0..w {
            by_byte[r >> 8].push(2 * index + usize::from(i + 1 == w));
            index += 1;
        }
    }
    assert_eq!(index, m);
    for (a, b) in by_byte.iter().enumerate() {
        assert_eq!(b.len(), sr.thin_cnt[a] as usize);
        let q: Vec<_> = b.iter().map(|&x| x >> 1).collect();
        if !q.is_empty() {
            crate::facts::observe(5, &q);
        }
    }
    let q = by_byte.concat();
    let mut seen = vec![false; m];
    let mut start = 0;
    for b in &k.bands {
        let d = b.dst() as usize;
        let end = b.end() as usize;
        let w = end - start;
        let code = b.code() as usize;
        let mut data = vec![d, m / 2];
        data.extend_from_slice(&q[start..end]);
        crate::facts::observe(7, &data);
        for (i, &v) in q[start..end].iter().enumerate() {
            assert!(!std::mem::replace(&mut seen[d + i], true));
            assert_eq!(k.edges[d + i] as usize, (code << bits) | (v >> 1));
        }
        if k.lens[code] == LONG {
            let word = long_word(&k.inline16[code], &k.spelling);
            let mut v = vec![w];
            v.extend(word.iter().map(|&x| x as usize));
            crate::facts::observe(10, &v);
        }
        start = end;
    }
    assert_eq!(start, m);
    let mut order = Vec::with_capacity(m);
    let mut codes = std::collections::VecDeque::with_capacity(m);
    let mut r = sr.mark as usize;
    for _ in 0..m {
        assert!(std::mem::replace(&mut seen[r], false));
        order.push(r);
        let e = k.edges[r] as usize;
        codes.push_back(e >> bits);
        r = e & ((1 << bits) - 1);
    }
    assert_eq!(r, sr.mark as usize);
    crate::facts::visit(&order, codes);
}
