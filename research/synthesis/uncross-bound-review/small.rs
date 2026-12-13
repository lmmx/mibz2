// Independent small-case check of the CR a argument (uncross.md).
// Uniqueness is decided by exhaustive enumeration of every L' with the same
// per-interval histograms whose LF is one cycle; the two-swap criterion is not used.
// Usage: small SIGMA MAXN
fn lyndon(sigma: u8, n: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new(); let total = (sigma as u64).pow(n as u32);
    for code in 0..total {
        let mut w = vec![0u8; n]; let mut c = code; for i in (0..n).rev() { w[i] = (c % sigma as u64) as u8; c /= sigma as u64; }
        if (1..n).all(|k| { let r: Vec<u8> = w[k..].iter().chain(w[..k].iter()).cloned().collect(); w < r }) { out.push(w); }
    }
    out
}
fn bwt(w: &[u8]) -> Vec<u8> {
    let n = w.len(); let mut rot: Vec<Vec<u8>> = (0..n).map(|k| w[k..].iter().chain(w[..k].iter()).cloned().collect()).collect();
    rot.sort(); rot.iter().map(|r| r[n - 1]).collect()
}
fn lf_of(l: &[u8]) -> Vec<usize> {
    let mut cnt = [0usize; 8]; for &c in l { cnt[c as usize] += 1; }
    let mut st = [0usize; 8]; let mut s = 0; for c in 0..8 { st[c] = s; s += cnt[c]; }
    l.iter().map(|&c| { let v = st[c as usize]; st[c as usize] += 1; v }).collect()
}
fn one_cycle(lf: &[usize]) -> bool { let n = lf.len(); let mut x = 0; for k in 1..=n { x = lf[x]; if x == 0 { return k == n; } } false }
fn crosses(a: (usize, usize), b: (usize, usize)) -> bool {
    let (p, q) = if a.0 < a.1 { a } else { (a.1, a.0) }; let (r, s) = if b.0 < b.1 { b } else { (b.1, b.0) };
    (p < r && r < q && q < s) || (r < p && p < s && s < q)
}
// count single-cycle fillings of the intervals with the given histograms, stopping at 2
fn count_fill(which: &[usize], rem: &mut Vec<[usize; 8]>, sigma: usize, cur: &mut Vec<u8>, pos: usize, found: &mut u32) {
    if *found >= 2 { return; }
    if pos == cur.len() { if one_cycle(&lf_of(cur)) { *found += 1; } return; }
    let k = which[pos];
    for c in 0..sigma { if rem[k][c] > 0 { rem[k][c] -= 1; cur[pos] = c as u8; count_fill(which, rem, sigma, cur, pos + 1, found); rem[k][c] += 1; } }
}
fn relax(n: usize, ch: &[(usize, usize, u64)], rot: usize) -> u64 {
    let p = n.next_power_of_two(); let mut g: std::collections::BTreeMap<(u32, usize), Vec<(usize, usize, u64)>> = Default::default();
    for &(s, t, w) in ch { let a0 = (s + n - rot) % n; let c0 = (t + n - rot) % n; let (a, c) = if a0 < c0 { (a0, c0) } else { (c0, a0) };
        let x = a * p / n; let y = c * p / n; let h = (usize::BITS - 1 - (x ^ y).leading_zeros()) as u32; g.entry((h, x >> (h + 1))).or_default().push((a, c, w)); }
    let mut tot = 0; for v in g.values_mut() { v.sort_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1))); let mut best = vec![0u64; v.len()]; let mut m = 0;
        for i in 0..v.len() { let mut q = 0; for j in 0..i { if v[j].1 >= v[i].1 { q = q.max(best[j]); } } best[i] = q + v[i].2; m = m.max(best[i]); } tot += m; }
    tot
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let sigma: u8 = a[1].parse().unwrap(); let maxn: usize = a[2].parse().unwrap();
    let (mut neck, mut parts, mut closed, mut unique) = (0u64, 0u64, 0u64, 0u64);
    let (mut crossing_in_unique, mut crossing_closed) = (0u64, 0u64);
    let (mut slack_exact, mut viol) = (0u64, 0u64);
    for n in 1..=maxn { for w in lyndon(sigma, n) {
        neck += 1; let l = bwt(&w); let lf = lf_of(&l); assert!(one_cycle(&lf) || n == 1);
        // lap time: follow LF from row 0 (any origin; crossing is rotation/reflection invariant)
        let mut time = vec![0usize; n]; let mut x = 0; for k in 0..n { time[x] = k; x = lf[x]; }
        // chains over gaps
        let mut pred = vec![usize::MAX; n];
        for g in 0..n.saturating_sub(1) { if l[g] == l[g + 1] { pred[lf[g]] = g; } }
        for mask in 0u32..(1u32 << (n.saturating_sub(1))) {
            parts += 1;
            // bit g set => cut between rank g and g+1
            let mut iv = Vec::new(); let mut s = 0; for g in 0..n { if g == n - 1 || mask & (1 << g) != 0 { iv.push((s, g + 1)); s = g + 1; } }
            let mut which = vec![0usize; n]; for (k, &(s, e)) in iv.iter().enumerate() { for r in s..e { which[r] = k; } }
            let hist: Vec<[usize; 8]> = iv.iter().map(|&(s, e)| { let mut h = [0; 8]; for r in s..e { h[l[r] as usize] += 1; } h }).collect();
            // closure: every letter c in interval v maps to one interval
            let ok = iv.iter().all(|&(s, e)| (0..sigma).all(|c| { let t: Vec<usize> = (s..e).filter(|&r| l[r] == c).map(|r| which[lf[r]]).collect(); t.windows(2).all(|p| p[0] == p[1]) }));
            if !ok { continue; } closed += 1;
            let mut found = 0; let mut cur = vec![0u8; n]; let mut rem = hist.clone();
            count_fill(&which, &mut rem, sigma as usize, &mut cur, 0, &mut found);
            assert!(found >= 1);
            let free: Vec<bool> = (0..n.saturating_sub(1)).map(|g| which[g] == which[g + 1]).collect();
            let terms: Vec<usize> = (0..n.saturating_sub(1)).filter(|&g| l[g] != l[g + 1]).collect();
            let wt = |g: usize| { let mut c = 1u64; let mut z = pred[g]; while z != usize::MAX { c += 1; z = pred[z]; } c };
            let ft: Vec<usize> = terms.iter().cloned().filter(|&g| free[g]).collect();
            let cross = ft.iter().any(|&p| ft.iter().any(|&q| crosses((time[p], time[p + 1]), (time[q], time[q + 1]))));
            if cross { crossing_closed += 1; }
            if found == 1 {
                unique += 1;
                if cross { crossing_in_unique += 1; }
                // closure-propagation: free gap's image is free
                for g in 0..n - 1 { if free[g] && l[g] == l[g + 1] { assert!(free[lf[g]]); } }
                let nfree = free.iter().filter(|&&f| f).count() as u64;
                let sum_ft: u64 = ft.iter().map(|&g| wt(g)).sum();
                // exact max-weight noncrossing subset of all terminals
                let tw: Vec<(usize, usize, u64)> = terms.iter().map(|&g| (time[g], time[g + 1], wt(g))).collect();
                let mut exact = 0; let t = tw.len(); assert!(t <= 20);
                for sub in 0u32..(1 << t) { let mut good = true; let mut s = 0;
                    'o: for i in 0..t { if sub & (1 << i) == 0 { continue; } s += tw[i].2; for j in 0..i { if sub & (1 << j) != 0 && crosses((tw[i].0, tw[i].1), (tw[j].0, tw[j].1)) { good = false; break 'o; } } }
                    if good { exact = exact.max(s); } }
                let rel = (0..4).map(|j| relax(n, &tw, j * n / 4)).min().unwrap_or(0);
                if !(nfree <= sum_ft && sum_ft <= exact && exact <= rel) { viol += 1; }
                slack_exact += exact - nfree;
            }
        }
    } }
    println!("sigma={} maxn={} necklaces={} partitions={} closed={} unique={} crossing_free_terminals_in_unique={} closed_with_crossing={} chain_inequality_violations={} total_exact_slack={}",
        sigma, maxn, neck, parts, closed, unique, crossing_in_unique, crossing_closed, viol, slack_exact);
}
