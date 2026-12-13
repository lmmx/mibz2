//! Diagonal self-bucket L-run algebra (`I(aaaa) -> Psi^4(Q)`) for sparse RLE1 count-site
//! and exact expanded-extent acquisition directly from `runs::front` records.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

/// One cyclic RLE1 quartet count-byte row discovered via `I(aaaa) -> Psi^4(Q)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountSite {
    /// Exact BWT row `q = Psi^4(p)` of the count byte (`F[q] == count`, `L[q] == rep`).
    pub row: u32,
    /// Repeated symbol `a` of the quartet `aaaa`.
    pub rep: u8,
    /// Count byte `y = F[q]` following `aaaa`.
    pub count: u8,
}

/// The three exact hazards that could invalidate unconditional local expansion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hazards {
    /// Cyclic `aaaaa` exists (`exists p in I(aaaa): F[Psi^4(p)] == a`).
    pub has_aaaaa: bool,
    /// Cyclic `aaaabbbb` exists (`exists p in I(aaaa): Psi^4(p) in I(bbbb)`).
    pub has_aaaabbbb: bool,
    /// A cyclic quartet crosses the finite seam or lacks its count byte
    /// (`exists p in I(aaaa): orig_ptr in {Psi(p), Psi^2(p), Psi^3(p), Psi^4(p)}`).
    pub has_seam: bool,
}

impl Hazards {
    #[inline]
    pub fn none(self) -> bool {
        !self.has_aaaaa && !self.has_aaaabbbb && !self.has_seam
    }
}

/// Per-block work and structural accounting for diagonal `Psi^4(Q)` acquisition.
#[derive(Clone, Copy, Debug, Default)]
pub struct Psi4Stats {
    pub total_records: usize,
    pub diag_records: usize,
    pub active_diag_syms: usize,
    pub active_quartet_syms: usize,
    pub rank_probes: usize,
    pub select_probes: usize,
    pub candidates: usize,
    pub zeros: usize,
    pub pos_growth: usize,
    pub needed_pass2: bool,
}

/// Result of diagonal `Psi^4(Q)` acquisition on one block.
#[derive(Clone, Debug)]
pub struct Psi4Result {
    /// Block pre-RLE1 length `n`.
    pub n: usize,
    /// Exact `F`-bucket starts `C[0..257]` (`C[256] == n`).
    pub col: [u32; 257],
    /// All cyclic count-byte rows `q = Psi^4(p)` sorted strictly ascending by `row`.
    pub sites: Vec<CountSite>,
    /// Certified exact expanded length `n - H[0] + G`, or `None` if any hazard exists.
    pub exact_len: Option<usize>,
    /// Exact upper bound on expanded length `n + G` (even with hazards).
    pub upper_len: usize,
    /// Exact hazard flags.
    pub hazards: Hazards,
    /// Work and structural counters.
    pub stats: Psi4Stats,
}

/// One diagonal self-run of symbol `a` inside `[C[a], C[a+1])`.
#[derive(Clone, Copy, Debug)]
struct DiagRun {
    start: u32,
    len: u32,
    diag_before: u32,
}

#[inline]
fn diag_rank(runs: &[DiagRun], y: u32, probes: &mut usize) -> u32 {
    *probes += 1;
    let i = runs.partition_point(|r| r.start < y);
    if i == 0 {
        return 0;
    }
    let r = runs[i - 1];
    r.diag_before + r.len.min(y - r.start)
}

#[inline]
fn diag_select(runs: &[DiagRun], k: u32, probes: &mut usize) -> u32 {
    *probes += 1;
    let i = runs.partition_point(|r| r.diag_before + r.len <= k);
    let r = runs[i];
    r.start + (k - r.diag_before)
}

/// Reusable scratch for zero-allocation-churn per-block `Psi^4(Q)` acquisition.
pub struct Psi4Scratch {
    diag_runs: [Vec<DiagRun>; 256],
    targets: [Vec<u32>; 256],
    cursor: [usize; 256],
}

impl Default for Psi4Scratch {
    fn default() -> Self {
        Self {
            diag_runs: std::array::from_fn(|_| Vec::new()),
            targets: std::array::from_fn(|_| Vec::new()),
            cursor: [0; 256],
        }
    }
}

/// Acquire exact expanded length, hazard certificate, and sorted `Psi^4(Q)` count-byte rows
/// directly from `runs::front` `u16` records (`(sym << 8) | len`), with hoisted F-bucket bounds.
pub fn acquire_from_records(
    records: &[u16],
    orig_ptr: u32,
    scratch: &mut Psi4Scratch,
) -> Psi4Result {
    let mut counts = [0u32; 256];
    let mut n = 0usize;
    for &rec in records {
        let a = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        counts[a] += len;
        n += len as usize;
    }
    acquire_with_counts(records, &counts, n, orig_ptr, scratch)
}

/// Same as `acquire_from_records`, accepting precomputed symbol `counts` (as held by `Runs`).
pub fn acquire_with_counts(
    records: &[u16],
    counts: &[u32; 256],
    n: usize,
    orig_ptr: u32,
    scratch: &mut Psi4Scratch,
) -> Psi4Result {
    let mut col = [0u32; 257];
    for a in 0..256 {
        col[a + 1] = col[a] + counts[a];
    }

    let mut stats = Psi4Stats {
        total_records: records.len(),
        ..Psi4Stats::default()
    };

    if n < 4 {
        return Psi4Result {
            n,
            col,
            sites: Vec::new(),
            exact_len: Some(n),
            upper_len: n,
            hazards: Hazards::default(),
            stats,
        };
    }

    // Pass 1 (hoisted fast path): single sequential scan over `records` to obtain
    // `base[a] = rank_a(L, C[a])` and ONLY diagonal self-runs (`a == bucket`).
    let mut seen = [0u32; 256];
    let mut base = [0u32; 256];
    let mut diag_total = [0u32; 256];
    for v in &mut scratch.diag_runs {
        v.clear();
    }

    let mut bucket = 0usize;
    while bucket < 256 && col[bucket + 1] == 0 {
        bucket += 1;
    }
    let mut b_end = col[bucket + 1];
    let mut row = 0u32;

    for &rec in records {
        let a = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        let end = row + len;
        if end < b_end {
            // Fast path (>99.8% of records): wholly inside current F-bucket!
            if a == bucket {
                let db = diag_total[a];
                scratch.diag_runs[a].push(DiagRun {
                    start: row,
                    len,
                    diag_before: db,
                });
                diag_total[a] = db + len;
                stats.diag_records += 1;
            }
            seen[a] += len;
            row = end;
        } else {
            // Rare F-bucket boundary crossing (at most 256 times per block!).
            let mut cur = row;
            while cur < end {
                let seg_end = end.min(b_end);
                let seg_len = seg_end - cur;
                if a == bucket {
                    let db = diag_total[a];
                    scratch.diag_runs[a].push(DiagRun {
                        start: cur,
                        len: seg_len,
                        diag_before: db,
                    });
                    diag_total[a] = db + seg_len;
                    stats.diag_records += 1;
                }
                seen[a] += seg_len;
                cur = seg_end;
                if cur == b_end {
                    bucket += 1;
                    while bucket < 256 && col[bucket] == col[bucket + 1] {
                        base[bucket] = seen[bucket];
                        bucket += 1;
                    }
                    if bucket < 256 {
                        base[bucket] = seen[bucket];
                        b_end = col[bucket + 1];
                    } else {
                        b_end = u32::MAX;
                    }
                }
            }
            row = end;
        }
    }
    debug_assert_eq!(row as usize, n);

    // Step 2: Diagonal self-bucket contraction `I(aa) -> I(aaa) -> I(aaaa)` purely on `diag_runs`.
    let mut fours = [(0u32, 0u32); 256];
    let mut active_syms = [0u8; 256];
    let mut active_count = 0usize;
    let mut active_mask = [0u64; 4];

    for a in 0..256 {
        let dt = diag_total[a];
        if dt < 3 {
            continue;
        }
        stats.active_diag_syms += 1;
        let dr = &scratch.diag_runs[a];
        let ca = col[a];
        let ba = base[a];

        let lo2 = ca + ba;
        let hi2 = lo2 + dt;

        let lo3 = ca + ba + diag_rank(dr, lo2, &mut stats.rank_probes);
        let hi3 = ca + ba + diag_rank(dr, hi2, &mut stats.rank_probes);
        if lo3 == hi3 {
            continue;
        }

        let lo4 = ca + ba + diag_rank(dr, lo3, &mut stats.rank_probes);
        let hi4 = ca + ba + diag_rank(dr, hi3, &mut stats.rank_probes);
        if lo4 == hi4 {
            continue;
        }

        fours[a] = (lo4, hi4);
        active_syms[active_count] = a as u8;
        active_count += 1;
        active_mask[a >> 6] |= 1u64 << (a & 63);
        stats.active_quartet_syms += 1;
        stats.candidates += (hi4 - lo4) as usize;
    }

    if active_count == 0 {
        return Psi4Result {
            n,
            col,
            sites: Vec::new(),
            exact_len: Some(n),
            upper_len: n,
            hazards: Hazards::default(),
            stats,
        };
    }

    // Step 3: Three diagonal Psi-steps `p -> Psi(p) -> Psi^2(p) -> Psi^3(p)` purely inside `diag_runs[a]`.
    let mut hazards = Hazards::default();
    for &a_u8 in &active_syms[..active_count] {
        let a = a_u8 as usize;
        let (lo4, hi4) = fours[a];
        let dr = &scratch.diag_runs[a];
        let ca = col[a];
        let ba = base[a];
        let t = &mut scratch.targets[a];
        t.clear();
        t.reserve((hi4 - lo4) as usize);
        scratch.cursor[a] = 0;

        for p in lo4..hi4 {
            let p1 = diag_select(dr, p - ca - ba, &mut stats.select_probes);
            if p1 == orig_ptr {
                hazards.has_seam = true;
            }
            let p2 = diag_select(dr, p1 - ca - ba, &mut stats.select_probes);
            if p2 == orig_ptr {
                hazards.has_seam = true;
            }
            let p3 = diag_select(dr, p2 - ca - ba, &mut stats.select_probes);
            if p3 == orig_ptr {
                hazards.has_seam = true;
            }
            t.push(p3 - ca);
        }
    }

    // Step 4 (Pass 2): Single masked linear scan over `records` resolving `q = Psi^4(p)` for
    // ONLY the active quartet symbols, with O(1) `aaaaa`, `aaaabbbb`, and seam checks.
    stats.needed_pass2 = true;
    let mut sites = Vec::with_capacity(stats.candidates);
    let mut seen2 = [0u32; 256];
    let mut bucket2 = 0usize;
    while bucket2 < 256 && col[bucket2 + 1] == 0 {
        bucket2 += 1;
    }
    let mut row2 = 0u32;
    let mut remaining = stats.candidates;
    let [m0, m1, m2, m3] = active_mask;

    // Fast path when only 1 active symbol exists (very common!) vs general 256-bit mask.
    if active_count == 1 {
        let target_a = active_syms[0] as usize;
        let target_hi = (target_a as u16) << 8;
        let t = &scratch.targets[target_a];
        let mut cur_idx = 0usize;
        let mut s0 = 0u32;
        let mut next_k = t[0];

        for &rec in records {
            let len = (rec & 0xFF) as u32;
            if (rec & 0xFF00) == target_hi {
                let s1 = s0 + len;
                while next_k < s1 {
                    let q = row2 + (next_k - s0);
                    while q >= col[bucket2 + 1] {
                        bucket2 += 1;
                    }
                    let y = bucket2 as u8;
                    if q == orig_ptr {
                        hazards.has_seam = true;
                    }
                    if y == target_a as u8 {
                        hazards.has_aaaaa = true;
                    }
                    let (fy_lo, fy_hi) = fours[y as usize];
                    if q >= fy_lo && q < fy_hi {
                        hazards.has_aaaabbbb = true;
                    }
                    if y == 0 {
                        stats.zeros += 1;
                    } else {
                        stats.pos_growth += (y as usize) - 1;
                    }
                    sites.push(CountSite {
                        row: q,
                        rep: target_a as u8,
                        count: y,
                    });
                    cur_idx += 1;
                    if cur_idx == t.len() {
                        remaining = 0;
                        break;
                    }
                    next_k = t[cur_idx];
                }
                s0 = s1;
                if remaining == 0 {
                    break;
                }
            }
            row2 += len;
        }
    } else {
        let mask_arr = [m0, m1, m2, m3];
        for &rec in records {
            let a = (rec >> 8) as usize;
            let len = (rec & 0xFF) as u32;
            if (mask_arr[a >> 6] & (1u64 << (a & 63))) != 0 {
                let t = &scratch.targets[a];
                let mut cur_idx = scratch.cursor[a];
                let s0 = seen2[a];
                let s1 = s0 + len;
                while cur_idx < t.len() && t[cur_idx] < s1 {
                    let q = row2 + (t[cur_idx] - s0);
                    while q >= col[bucket2 + 1] {
                        bucket2 += 1;
                    }
                    let y = bucket2 as u8;
                    if q == orig_ptr {
                        hazards.has_seam = true;
                    }
                    if y == a as u8 {
                        hazards.has_aaaaa = true;
                    }
                    let (fy_lo, fy_hi) = fours[y as usize];
                    if q >= fy_lo && q < fy_hi {
                        hazards.has_aaaabbbb = true;
                    }
                    if y == 0 {
                        stats.zeros += 1;
                    } else {
                        stats.pos_growth += (y as usize) - 1;
                    }
                    sites.push(CountSite {
                        row: q,
                        rep: a as u8,
                        count: y,
                    });
                    cur_idx += 1;
                    remaining -= 1;
                }
                scratch.cursor[a] = cur_idx;
                seen2[a] = s1;
                if remaining == 0 {
                    break;
                }
            }
            row2 += len;
        }
    }
    debug_assert_eq!(remaining, 0);
    debug_assert!(sites.windows(2).all(|w| w[0].row < w[1].row));

    let upper_len = n + stats.pos_growth;
    let exact_len = hazards.none().then(|| n - stats.zeros + stats.pos_growth);

    Psi4Result {
        n,
        col,
        sites,
        exact_len,
        upper_len,
        hazards,
        stats,
    }
}

/// Convert a raw last column `L` into CAP=127 `u16` records and run `acquire_from_records`.
#[allow(dead_code)]
pub fn acquire_from_column(last: &[u8], orig_ptr: u32, scratch: &mut Psi4Scratch) -> Psi4Result {
    let mut records = Vec::new();
    let mut i = 0;
    while i < last.len() {
        let c = last[i];
        let mut j = i + 1;
        while j < last.len() && last[j] == c {
            j += 1;
        }
        let mut rem = j - i;
        while rem > 0 {
            let take = rem.min(127);
            records.push(((c as u16) << 8) | (take as u16));
            rem -= take;
        }
        i = j;
    }
    acquire_from_records(&records, orig_ptr, scratch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_unrle(x: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(x.len());
        let mut i = 0;
        while i < x.len() {
            if i + 4 <= x.len() && x[i..i + 4].iter().all(|&b| b == x[i]) {
                let c = *x.get(i + 4)?;
                out.extend_from_slice(&x[i..i + 4]);
                out.resize(out.len() + c as usize, x[i]);
                i += 5;
            } else {
                out.push(x[i]);
                i += 1;
            }
        }
        Some(out)
    }

    fn reference_bwt_and_sites(x: &[u8]) -> (Vec<u8>, u32, Vec<CountSite>, Vec<u32>, Vec<u32>) {
        let n = x.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = x[(a + k) % n];
                let cb = x[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let l: Vec<u8> = rots.iter().map(|&r| x[(r + n - 1) % n]).collect();
        let primary = rots.iter().position(|&r| r == 0).unwrap() as u32;

        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut col = [0u32; 257];
        for a in 0..256 {
            col[a + 1] = col[a] + counts[a];
        }
        let mut cur = col;
        let mut lf = vec![0u32; n];
        let mut psi = vec![0u32; n];
        for (i, &b) in l.iter().enumerate() {
            let dest = cur[b as usize];
            cur[b as usize] += 1;
            lf[i] = dest;
            psi[dest as usize] = i as u32;
        }

        let mut sites = Vec::new();
        if n >= 4 {
            for p in 0..n {
                let a = x[rots[p]];
                let p1 = psi[p] as usize;
                let p2 = psi[p1] as usize;
                let p3 = psi[p2] as usize;
                let q = psi[p3] as usize;
                if x[rots[p1]] == a && x[rots[p2]] == a && x[rots[p3]] == a {
                    sites.push(CountSite {
                        row: q as u32,
                        rep: a,
                        count: x[rots[q]],
                    });
                }
            }
            sites.sort_by_key(|s| s.row);
        }
        (l, primary, sites, lf, psi)
    }

    #[test]
    fn exhaustive_95570_short_words_and_local_direction_independence() {
        let mut scratch = Psi4Scratch::default();
        let mut total_words = 0usize;
        let mut certified = 0usize;
        let mut changed_sizes = 0usize;
        let mut malformed_refused = 0usize;
        let mut hazard_resolved_exact = 0usize;

        for (alphabet, limit) in [(&[0u8, 1, 4, 255][..], 8usize), (&[0u8, 255][..], 12usize)] {
            for n in 1..=limit {
                let count = alphabet.len().pow(n as u32);
                for mut code in 0..count {
                    total_words += 1;
                    let x: Vec<u8> = (0..n)
                        .map(|_| {
                            let b = alphabet[code % alphabet.len()];
                            code /= alphabet.len();
                            b
                        })
                        .collect();
                    let (l, primary, ref_sites, lf, psi) = reference_bwt_and_sites(&x);
                    let res = acquire_from_column(&l, primary, &mut scratch);
                    assert_eq!(res.sites, ref_sites, "sites mismatch on {x:?}");

                    let actual = scan_unrle(&x);
                    if actual.is_none() {
                        malformed_refused += 1;
                        assert!(res.exact_len.is_none());
                    }

                    let mut tag: Vec<Option<CountSite>> = vec![None; n];
                    for &s in &res.sites {
                        tag[s.row as usize] = Some(s);
                    }

                    if let Some(el) = res.exact_len {
                        certified += 1;
                        let expected = actual.as_ref().unwrap();
                        assert_eq!(el, expected.len());
                        if el != n {
                            changed_sizes += 1;
                        }

                        let mut fwd = Vec::with_capacity(el);
                        let mut r = primary as usize;
                        for _ in 0..n {
                            if let Some(s) = tag[r] {
                                fwd.resize(fwd.len() + s.count as usize, s.rep);
                            } else {
                                let b = res.col.partition_point(|&c| c <= r as u32) - 1;
                                fwd.push(b as u8);
                            }
                            r = psi[r] as usize;
                        }
                        assert_eq!(&fwd, expected);

                        let mut bwd = vec![0u8; el];
                        let mut write_pos = el;
                        let mut cur = primary as usize;
                        for _ in 0..n {
                            let prev = lf[cur] as usize;
                            if let Some(s) = tag[prev] {
                                let cnt = s.count as usize;
                                write_pos -= cnt;
                                bwd[write_pos..write_pos + cnt].fill(s.rep);
                            } else {
                                write_pos -= 1;
                                bwd[write_pos] = l[cur];
                            }
                            cur = prev;
                        }
                        assert_eq!(write_pos, 0);
                        assert_eq!(&bwd, expected);
                    } else if let Some(expected) = actual {
                        let mut fwd = Vec::new();
                        let mut r = primary as usize;
                        let mut next_allowed = 4usize;
                        for d in 0..n {
                            if let Some(s) = tag[r] {
                                if d >= next_allowed {
                                    fwd.resize(fwd.len() + s.count as usize, s.rep);
                                    next_allowed = d + 5;
                                    r = psi[r] as usize;
                                    continue;
                                }
                            }
                            let b = res.col.partition_point(|&c| c <= r as u32) - 1;
                            fwd.push(b as u8);
                            r = psi[r] as usize;
                        }
                        assert_eq!(&fwd, &expected);
                        hazard_resolved_exact += 1;
                    }
                }
            }
        }

        assert_eq!(total_words, 95_570);
        assert_eq!(certified, 86_868);
        assert_eq!(changed_sizes, 3_315);
        assert_eq!(malformed_refused, 1_526);
        assert_eq!(hazard_resolved_exact, 95_570 - 86_868 - 1_526);
        println!(
            "ALL 95,570 SHORT WORDS EXACT: certified={certified}, changed_sizes={changed_sizes}, \
             malformed_refused={malformed_refused}, hazard_resolved_exact={hazard_resolved_exact}"
        );
    }
}
