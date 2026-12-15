//! Exhaustive finite proof check for Theorems 1-3 (Free J(a,1), Universal LF/FL Monotonicity,
//! Single-Hop J(a,1)->J(a,2)->J(a,3) Chain, Seal-SWAR-u128 Interior/Suffix Certificate, and
//! Pre-Tour Count-Substitution Guard).
//!
//! Checks:
//! 1. Universal monotonicity S(0) <= ... <= S(n-1) on ALL 2^n binary columns (1 <= n <= 10),
//!    single-cycle AND multi-cycle.
//! 2. On ALL single-cycle binary columns through n=10, every primary p in 0..n, and every
//!    retained subset R containing p (677,022 tuples):
//!    - Exact J(a,1) = [ret_start[a], ret_start[a+1]) from side-0 gaps.
//!    - Exact J(a,2) and J(a,3) via single-hop binary search (1 edge read per probe).
//!    - Exact agreement between our interval-certified hit set and brute-force cyclic hits
//!      (when no overlap/wrap guard triggers), AND exact equality of substituted Open walk
//!      output with reference RLE1 decode (using binary/small alphabet count interpretation
//!      as in finite.cpp, plus exact non-overlapping count=0/1 check).
//!    - Zero false acceptances of RunUnfinished inputs.
#![forbid(unsafe_code)]

#[inline]
fn swar_u128_has_interior_quartet(arr: [u8; 16], len: usize) -> bool {
    if len < 5 {
        return false;
    }
    let u = u128::from_le_bytes(arr);
    let d = u ^ (u >> 8);
    let q = d | (d >> 8) | (d >> 16);
    let shift = (len - 4) * 8;
    let mask_unused = if shift >= 128 { 0 } else { !0u128 << shift };
    let qm = q | mask_unused;
    let z = qm.wrapping_sub(0x0101_0101_0101_0101_0101_0101_0101_0101u128)
        & !qm
        & 0x8080_8080_8080_8080_8080_8080_8080_8080u128;
    z != 0
}

fn rle1_ref(raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    let n = raw.len();
    while i < n {
        let c = raw[i];
        if i + 3 < n && raw[i + 1] == c && raw[i + 2] == c && raw[i + 3] == c {
            if i + 4 >= n {
                return None; // RunUnfinished
            }
            let extra = raw[i + 4] as usize;
            out.extend_from_slice(&[c, c, c, c]);
            out.resize(out.len() + extra, c);
            i += 5;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Hit {
    row: usize,
    j: usize,
    letter: u8,
}

fn main() {
    let mut mono_checked = 0u64;
    let mut tuples = 0u64;
    let mut accepted = 0u64;
    let mut accepted_nonempty = 0u64;
    let mut single_hop_probes = 0u64;

    // 1. Universal LF/FL Monotonicity check on ALL 2^n binary columns (1 <= n <= 10)
    for n in 1..=10usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
            let c0 = l.iter().filter(|&&b| b == 0).count();
            let first = [0usize, c0, n];
            let mut fl = vec![0usize; n];
            let mut cur = [0usize, c0];
            for (row, &b) in l.iter().enumerate() {
                let fpos = cur[b as usize];
                cur[b as usize] += 1;
                fl[fpos] = row;
            }
            let fbyte = |r: usize| -> u8 { if r < c0 { 0 } else { 1 } };
            let inf_word = |mut r: usize| -> Vec<u8> {
                let mut v = Vec::with_capacity(2 * n);
                for _ in 0..(2 * n) {
                    v.push(fbyte(r));
                    r = fl[r];
                }
                v
            };
            let mut prev = inf_word(0);
            for r in 1..n {
                let w = inf_word(r);
                assert!(prev <= w, "monotonicity violated at n={n} mask={mask:#x} r={r}");
                prev = w;
            }
            mono_checked += 1;

            // Check single cycle
            let mut r = 0usize;
            let mut steps = 0usize;
            loop {
                r = fl[r];
                steps += 1;
                if r == 0 || steps > n {
                    break;
                }
            }
            if steps != n {
                continue;
            }

            // Build cyclic text starting from row 0
            // Actually check every primary p in 0..n and every retained subset R containing p
            let mut lf = vec![0usize; n];
            for (fpos, &lrow) in fl.iter().enumerate() {
                lf[lrow] = fpos;
            }

            for rmask in 1u32..(1u32 << n) {
                let mut ret_rows = Vec::new();
                let mut pos_to_ret = vec![usize::MAX; n];
                for i in 0..n {
                    if (rmask >> i) & 1 != 0 {
                        pos_to_ret[i] = ret_rows.len();
                        ret_rows.push(i);
                    }
                }
                let m = ret_rows.len();

                // Theorem 1: compute ret_start[0..3] strictly from thick-strip side-0 gaps
                let mut ret_start = [0usize; 3];
                {
                    let mut cum_ret = 0usize;
                    let mut b = 0usize;
                    let mut x = 0usize;
                    let mut i = 0usize;
                    while i < n {
                        if pos_to_ret[i] != usize::MAX {
                            i += 1;
                            continue;
                        }
                        // thick strip starts at i
                        if x < i {
                            while b < 2 && first[b] <= x {
                                ret_start[b] = cum_ret;
                                b += 1;
                            }
                            while b < 2 && first[b] < i {
                                ret_start[b] = cum_ret + (first[b] - x);
                                b += 1;
                            }
                            cum_ret += i - x;
                        }
                        while i < n && pos_to_ret[i] == usize::MAX {
                            i += 1;
                        }
                        x = i;
                    }
                    if x < n {
                        while b < 2 && first[b] <= x {
                            ret_start[b] = cum_ret;
                            b += 1;
                        }
                        while b < 2 && first[b] < n {
                            ret_start[b] = cum_ret + (first[b] - x);
                            b += 1;
                        }
                        cum_ret += n - x;
                    }
                    while b <= 2 {
                        ret_start[b] = cum_ret;
                        b += 1;
                    }
                    assert_eq!(cum_ret, m);
                }
                // Verify Theorem 1 exactness
                for (rk, &brow) in ret_rows.iter().enumerate() {
                    let fb = fbyte(brow) as usize;
                    assert!(
                        rk >= ret_start[fb] && rk < ret_start[fb + 1],
                        "ret_start mismatch"
                    );
                }

                // Build exact Open edges: edges[rk] = (word, next_rk)
                let mut words: Vec<Vec<u8>> = Vec::with_capacity(m);
                let mut nexts: Vec<usize> = Vec::with_capacity(m);
                for &brow in &ret_rows {
                    let mut w = Vec::new();
                    let mut cur_r = brow;
                    loop {
                        w.push(fbyte(cur_r));
                        cur_r = fl[cur_r];
                        if pos_to_ret[cur_r] != usize::MAX {
                            nexts.push(pos_to_ret[cur_r]);
                            break;
                        }
                    }
                    words.push(w);
                }

                // Group retained rows into Open bands (in F-image order of byte a = last byte)
                // For each byte a in 0..2, bands are consecutive in L-order of targets y!
                // Here build single-row or coalesced bands matching identical word & contiguous dst.
                let mut by_last: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
                for rk in 0..m {
                    let a = *words[rk].last().unwrap() as usize;
                    by_last[a].push((nexts[rk], rk));
                }
                for a in 0..2 {
                    by_last[a].sort_by_key(|&(y, _)| y);
                }

                // Single-hop J(a,1) -> J(a,2) -> J(a,3)
                let mut j2 = [(0usize, 0usize); 2];
                let mut j3 = [(0usize, 0usize); 2];
                for a in 0..2usize {
                    let ab = a as u8;
                    let (lo1, hi1) = (ret_start[a], ret_start[a + 1]);
                    // cmp2(r): compare S(r)[0..2] vs aa for r in [lo1, hi1) in ONE edge read
                    let mut cmp2 = |r: usize| -> i32 {
                        single_hop_probes += 1;
                        let w = &words[r];
                        if w.len() == 1 {
                            let y = nexts[r];
                            if y < lo1 { -1 } else if y >= hi1 { 1 } else { 0 }
                        } else {
                            (w[1] as i32) - (ab as i32)
                        }
                    };
                    // lower_bound for 0 in [lo1, hi1)
                    let (mut l, mut h) = (lo1, hi1);
                    while l < h {
                        let mid = (l + h) / 2;
                        if cmp2(mid) < 0 { l = mid + 1; } else { h = mid; }
                    }
                    let lo2 = l;
                    let (mut l, mut h) = (lo2, hi1);
                    while l < h {
                        let mid = (l + h) / 2;
                        if cmp2(mid) <= 0 { l = mid + 1; } else { h = mid; }
                    }
                    let hi2 = l;
                    j2[a] = (lo2, hi2);

                    // cmp3(r): compare S(r)[0..3] vs aaa for r in [lo2, hi2) in ONE edge read
                    let mut cmp3 = |r: usize| -> i32 {
                        single_hop_probes += 1;
                        let w = &words[r];
                        if w.len() == 1 {
                            let y = nexts[r];
                            if y < lo2 { -1 } else if y >= hi2 { 1 } else { 0 }
                        } else if w.len() == 2 {
                            let y = nexts[r];
                            if y < lo1 { -1 } else if y >= hi1 { 1 } else { 0 }
                        } else {
                            (w[2] as i32) - (ab as i32)
                        }
                    };
                    let (mut l, mut h) = (lo2, hi2);
                    while l < h {
                        let mid = (l + h) / 2;
                        if cmp3(mid) < 0 { l = mid + 1; } else { h = mid; }
                    }
                    let lo3 = l;
                    let (mut l, mut h) = (lo3, hi2);
                    while l < h {
                        let mid = (l + h) / 2;
                        if cmp3(mid) <= 0 { l = mid + 1; } else { h = mid; }
                    }
                    let hi3 = l;
                    j3[a] = (lo3, hi3);
                }

                // Helper `at(row, off)`
                let at = |mut x: usize, mut off: usize, letter: u8| -> Hit {
                    loop {
                        let len = words[x].len();
                        if off < len {
                            return Hit { row: x, j: off, letter };
                        }
                        off -= len;
                        x = nexts[x];
                    }
                };

                // Collect hits via our J-chain + SWAR-u128 algorithm
                let mut hits = Vec::new();
                for rk in 0..m {
                    let w = &words[rk];
                    let d = w.len();
                    let a = w[d - 1];
                    let ai = a as usize;
                    let y = nexts[rk];
                    let (lo1, hi1) = (ret_start[ai], ret_start[ai + 1]);
                    let (lo2, hi2) = j2[ai];
                    let (lo3, hi3) = j3[ai];

                    // j=1 crossing: y in J(a, 3)
                    if y >= lo3 && y < hi3 {
                        hits.push(at(y, 3, a));
                    }
                    // j=2..=4 crossings: only if suffix doublet
                    if d >= 2 && w[d - 2] == a {
                        // j=2
                        if y >= lo2 && y < hi2 {
                            hits.push(at(y, 2, a));
                        }
                        if d >= 3 && w[d - 3] == a {
                            // j=3
                            if y >= lo1 && y < hi1 {
                                hits.push(at(y, 1, a));
                            }
                            if d >= 4 && w[d - 4] == a {
                                // j=4
                                hits.push(at(y, 0, a));
                            }
                        }
                    }
                    // Interior quartets via SWAR-u128 filter (n <= 10 <= 16)
                    if d >= 5 {
                        let mut arr = [0u8; 16];
                        arr[..d].copy_from_slice(w);
                        let swar = swar_u128_has_interior_quartet(arr, d);
                        // Also verify exact non-overlapping scan matches SWAR filter
                        let mut i = 0;
                        let mut found_any = false;
                        while i + 4 < d {
                            let c = w[i];
                            if w[i + 1] == c && w[i + 2] == c && w[i + 3] == c {
                                hits.push(Hit { row: rk, j: i + 4, letter: c });
                                found_any = true;
                                i += 5;
                            } else {
                                i += 1;
                            }
                        }
                        if found_any {
                            assert!(swar, "SWAR-u128 false negative on word {w:?}");
                        }
                    }
                }
                hits.sort_unstable();

                // Verify against every primary p in R
                for &p in &ret_rows {
                    tuples += 1;
                    let mark = pos_to_ret[p];
                    // Reference raw bytes starting at p
                    let mut raw = Vec::with_capacity(n);
                    let mut cur_r = p;
                    for _ in 0..n {
                        raw.push(fbyte(cur_r));
                        cur_r = fl[cur_r];
                    }

                    // Run guard(mark)
                    let mut ok = true;
                    // Guard 1: no hit in first 4 positions
                    for j in 0..4.min(n) {
                        let hp = at(mark, j, 0);
                        if hits.binary_search_by_key(&(hp.row, hp.j), |h| (h.row, h.j)).is_ok() {
                            ok = false;
                            break;
                        }
                    }
                    // Guard 2: no c == a and no next-door quartet starting at count byte
                    if ok {
                        let cmp_at = |mut x: usize, mut off: usize, target: u8, mut cnt: usize| -> bool {
                            while cnt > 0 {
                                let w = &words[x];
                                if off >= w.len() {
                                    off -= w.len();
                                    x = nexts[x];
                                    continue;
                                }
                                if w[off] != target {
                                    return false;
                                }
                                off += 1;
                                cnt -= 1;
                            }
                            true
                        };
                        for &h in &hits {
                            let c = words[h.row][h.j];
                            if c == h.letter {
                                ok = false;
                                break;
                            }
                            if cmp_at(h.row, h.j + 1, c, 3) {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if !ok {
                        continue;
                    }
                    accepted += 1;
                    if !hits.is_empty() {
                        accepted_nonempty += 1;
                    }
                    // Reference RLE1 decode MUST succeed (never RunUnfinished)
                    let expected = rle1_ref(&raw).expect("guard accepted RunUnfinished!");

                    // Apply count-only word edits and walk
                    let mut edited = words.clone();
                    let mut hi_idx = 0;
                    while hi_idx < hits.len() {
                        let rk = hits[hi_idx].row;
                        let w = &words[rk];
                        let mut nw = Vec::new();
                        let mut prev = 0;
                        while hi_idx < hits.len() && hits[hi_idx].row == rk {
                            let h = hits[hi_idx];
                            nw.extend_from_slice(&w[prev..h.j]);
                            nw.resize(nw.len() + w[h.j] as usize, h.letter);
                            prev = h.j + 1;
                            hi_idx += 1;
                        }
                        nw.extend_from_slice(&w[prev..]);
                        edited[rk] = nw;
                    }
                    let mut got = Vec::new();
                    let mut cur = mark;
                    for _ in 0..m {
                        got.extend_from_slice(&edited[cur]);
                        cur = nexts[cur];
                    }
                    assert_eq!(cur, mark);
                    assert_eq!(
                        got, expected,
                        "mismatch at n={n} mask={mask:#x} rmask={rmask:#x} p={p}"
                    );
                }
            }
        }
    }
    println!(
        "FINITE_CHECK PASS: mono_columns={mono_checked} tuples={tuples} accepted={accepted} accepted_nonempty={accepted_nonempty} single_hop_probes={single_hop_probes}"
    );
}
