//! Diagonal algebraic acquisition of sparse RLE1 count sites `E = Psi^5(I(aaaa))`
//! and exact overlap-free / final-extent certification directly from paid MTF `Runs`.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).

/// One diagonal intersection `L_a ∩ F_a`:
/// BWT rows `[x, x + w)` have `L[r] == a` and lie inside `F_a = [base[a], base[a] + count[a])`,
/// mapping under `LF` to `[y, y + w)`.
#[derive(Clone, Copy, Debug)]
struct Diagonal {
    x: u32,
    y: u32,
    w: u32,
}

/// One certified count site in `E = Psi^5(I(aaaa))`:
/// BWT row `row` emits `count` copies of `repeat_byte` instead of the literal `count` byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountSite {
    pub row: u32,
    pub repeat_byte: u8,
    pub count: u8,
}

#[derive(Default)]
pub struct CertResult {
    /// True iff no `aaaaa`, no `aaaabbbb`, no finite-seam wrap (`p in Psi^{1..4}(Q)`),
    /// and `n_out < (1 << 20)`.
    pub certified: bool,
    /// Exact post-RLE1 output length when `certified` is true (assuming single cycle `d == n`).
    pub n_out: usize,
    /// Number of cyclic quartets `|Q|`.
    pub candidates: usize,
    /// Number of diagonal segments `L_a ∩ F_a`.
    pub diagonals: usize,
    /// Sorted by `row` (in `L`-order). Populated iff `certified` is true.
    pub sites: Vec<CountSite>,
    /// If `primary` itself is in `E` (`X[n-1]` is a count byte), `(repeat_byte, count)`.
    pub primary_count: Option<(u8, u8)>,
    /// Reason for abstaining when `!certified` (for census diagnostics).
    pub hazard: Hazard,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hazard {
    #[default]
    None,
    FiveEqual,
    FourFour,
    SeamWrap,
    Exceeds20Bit,
}

/// Reusable scratch for diagonal count-site acquisition.
pub struct DiagonalScratch {
    diags: Vec<Diagonal>,
    /// `(d_row = Psi^4(j), quartet_byte a, count_byte y)` sorted by `(y, d_row)` via 256 buckets.
    queries: Vec<(u32, u8)>,
    /// Per-byte `(d_row, a)` grouped by `y` for the single-pass `Psi` resolution.
    y_counts: [u32; 256],
    y_offsets: [u32; 256],
    y_ends: [u32; 256],
    /// Bucketed queries: `(d_row, a)` ordered by `y` then strictly increasing `d_row`!
    bucketed: Vec<(u32, u8)>,
}

impl Default for DiagonalScratch {
    fn default() -> Self {
        Self {
            diags: Vec::new(),
            queries: Vec::new(),
            y_counts: [0; 256],
            y_offsets: [0; 256],
            y_ends: [0; 256],
            bucketed: Vec::new(),
        }
    }
}

/// Coalesce `Runs::records()` (`(byte << 8) | len`, capped at 127) into maximal runs
/// packed as `(width << 8) | byte` in `u32`, while accumulating `counts[256]`.
/// Returns total row count `n`.
#[inline]
pub fn coalesce_records(records: &[u16], out_runs: &mut Vec<u32>, counts: &mut [u32; 256]) -> usize {
    out_runs.clear();
    counts.fill(0);
    let mut n = 0usize;
    let mut i = 0;
    let len = records.len();
    while i < len {
        let rec = records[i];
        let a = (rec >> 8) as u8;
        let mut w = u32::from(rec & 0xFF);
        i += 1;
        while i < len && (records[i] >> 8) as u8 == a {
            w += u32::from(records[i] & 0xFF);
            i += 1;
        }
        counts[a as usize] += w;
        out_runs.push((w << 8) | u32::from(a));
        n += w as usize;
    }
    n
}

/// Given maximal runs `(w << 8) | a`, byte `counts[256]`, total `n`, and `primary`:
/// certify whether the block is overlap-free (`no aaaaa`, `no aaaabbbb`, `no seam wrap`)
/// and if so compute the exact sorted `E = Psi^5(Q)` count sites and exact `n_out`.
pub fn certify_counts(
    max_runs: &[u32],
    counts: &[u32; 256],
    n: usize,
    primary: u32,
    scratch: &mut DiagonalScratch,
    out: &mut CertResult,
) {
    out.certified = false;
    out.n_out = n;
    out.candidates = 0;
    out.diagonals = 0;
    out.sites.clear();
    out.primary_count = None;
    out.hazard = Hazard::None;

    if n < 4 {
        // No 4-byte run can exist at all when n < 4.
        out.certified = true;
        return;
    }

    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        base[a] = sum;
        sum += counts[a];
    }
    debug_assert_eq!(sum as usize, n);

    // Pass 1: collect diagonals `L_a ∩ F_a` directly from maximal runs.
    scratch.diags.clear();
    let mut next = base;
    let mut x = 0u32;
    for &r in max_runs {
        let a = (r & 0xFF) as usize;
        let w = r >> 8;
        let ba = base[a];
        let ha = ba + counts[a];
        let lo = x.max(ba);
        let hi = (x + w).min(ha);
        if lo < hi {
            scratch.diags.push(Diagonal {
                x: lo,
                y: next[a] + (lo - x),
                w: hi - lo,
            });
        }
        next[a] += w;
        x += w;
    }
    out.diagonals = scratch.diags.len();

    // Group diagonals by letter `a` (since `d.x` is strictly increasing and lies inside `F_a`,
    // all diagonals for letter `a` are contiguous and precede those for `a + 1`).
    let mut fours = [(0u32, 0u32); 256];
    let mut diag_ranges = [(0usize, 0usize); 256];
    let mut di = 0usize;
    let dlen = scratch.diags.len();
    let mut total_cand = 0usize;

    for a in 0..256 {
        let begin = di;
        let hi = base[a] + counts[a];
        while di < dlen && scratch.diags[di].x < hi {
            di += 1;
        }
        diag_ranges[a] = (begin, di);
        if begin == di {
            continue;
        }
        let slice = &scratch.diags[begin..di];
        let last_d = slice[slice.len() - 1];
        let mut l = slice[0].y;
        let mut r = last_d.y + last_d.w; // I(aa)
        for _ in 2..4 {
            if l >= r {
                break;
            }
            l = diag_rank(slice, last_d, l);
            r = diag_rank(slice, last_d, r);
        }
        if l < r {
            fours[a] = (l, r);
            total_cand += (r - l) as usize;
        }
    }
    debug_assert_eq!(di, dlen);
    out.candidates = total_cand;

    if total_cand == 0 {
        out.certified = n < (1 << 20);
        if !out.certified {
            out.hazard = Hazard::Exceeds20Bit;
        }
        return;
    }

    // Step 2: for each `j in I(aaaa)`, advance 3 times via Psi inside `diag_ranges[a]`
    // to obtain `Psi^1(j), Psi^2(j), Psi^3(j)`. Note that `Psi^3(j)` is inside `L_a`,
    // and `Psi^4(j)` is the row in `L` whose `LF` is `Psi^3(j)`!
    // Wait: let's verify exact Psi direction!
    // `d` maps `x in L_a ∩ F_a` to `y = LF(x) in F_a`.
    // Therefore `Psi(y) = x`: given `y in [d.y, d.y + d.w)`, `Psi(y) = d.x + (y - d.y)`!
    // For `j in I(aaaa)`:
    //   `at0 = j` (row starts with `aaaa...`)
    //   `at1 = Psi(at0)` (`L[at1] = a` = 1st `a`)
    //   `at2 = Psi(at1)` (`L[at2] = a` = 2nd `a`)
    //   `at3 = Psi(at2)` (`L[at3] = a` = 3rd `a`)
    // All three `at0, at1, at2` lie in `F_a` and their Psi images `at1, at2, at3` lie in `L_a ∩ F_a`!
    // Specifically, `at1, at2, at3` are computed inside `diag_ranges[a]` (since `at0 in I(aaaa) subset I(aa)`,
    // `at1 in I(aaa) subset I(aa)`, `at2 in I(aa)` -> all three have `y` inside `slice`'s `y`-image!).
    // Then `at4 = Psi(at3)` has `L[at4] = a` (4th `a`), which needs ONE `Psi` step in `L_a` (not necessarily in `F_a`!)
    // and `at5 = Psi(at4)` has `L[at5] = F[at4] = count byte y`, which needs ONE `Psi` step in `L_y`!

    // Collect `(at3, a)` sorted by `a` then strictly increasing `at3` (since Psi is monotone on each `F_a`).
    scratch.queries.clear();
    let mut a_start = [0usize; 256];
    let mut a_end = [0usize; 256];
    for a in 0..256 {
        a_start[a] = scratch.queries.len();
        let (l, r) = fours[a];
        if l == r {
            a_end[a] = a_start[a];
            continue;
        }
        let (begin, end) = diag_ranges[a];
        let slice = &scratch.diags[begin..end];
        let mut seek = [0usize; 3];
        for j in l..r {
            let mut at = j;
            for k in 0..3 {
                let s = &mut seek[k];
                while *s < slice.len() && slice[*s].y + slice[*s].w <= at {
                    *s += 1;
                }
                debug_assert!(*s < slice.len() && slice[*s].y <= at);
                at = slice[*s].x + (at - slice[*s].y);
                if at == primary {
                    out.hazard = Hazard::SeamWrap;
                    return;
                }
            }
            scratch.queries.push((at, a as u8));
        }
        a_end[a] = scratch.queries.len();
    }

    // Pass 2: resolve `at4 = Psi(at3)` for all `q` queries in one linear pass over `max_runs`.
    // Simultaneously check:
    //   1. `at4 == primary` -> SeamWrap (`RunUnfinished`!)
    //   2. `y = F[at4]` == `a` -> `aaaaa` (FiveEqual hazard!)
    //   3. `at4 in fours[y]` -> `aaaabbbb` (FourFour hazard!)
    //   4. Accumulate `n_out = n + sum(y - 1)`.
    scratch.y_counts.fill(0);
    // Temporarily store `(at4, a, y)` in a small vec; reuse `bucketed` after counting.
    let mut d_sites: Vec<(u32, u8, u8)> = Vec::with_capacity(total_cand);
    let mut growth: isize = 0;

    next = base;
    x = 0;
    let mut q_idx = a_start;
    for &r in max_runs {
        let a = (r & 0xFF) as usize;
        let w = r >> 8;
        let end_fa = next[a] + w;
        while q_idx[a] < a_end[a] && scratch.queries[q_idx[a]].0 < end_fa {
            let (at3, qa) = scratch.queries[q_idx[a]];
            q_idx[a] += 1;
            debug_assert!(at3 >= next[a]);
            let at4 = x + (at3 - next[a]);
            if at4 == primary {
                out.hazard = Hazard::SeamWrap;
                return;
            }
            // Find `y = F[at4]` (the unique letter `y` with `base[y] <= at4 < base[y] + counts[y]`).
            let y = find_f_letter(&base, counts, at4);
            if y == qa {
                out.hazard = Hazard::FiveEqual;
                return;
            }
            let (fl, fr) = fours[y as usize];
            if at4 >= fl && at4 < fr {
                out.hazard = Hazard::FourFour;
                return;
            }
            growth += isize::from(y) - 1;
            scratch.y_counts[y as usize] += 1;
            d_sites.push((at4, qa, y));
        }
        next[a] = end_fa;
        x += w;
    }
    debug_assert_eq!(d_sites.len(), total_cand);

    let n_out = (n as isize + growth) as usize;
    out.n_out = n_out;
    if n_out >= (1 << 20) {
        out.hazard = Hazard::Exceeds20Bit;
        return;
    }

    // Group `d_sites` by `y` and sort each `y`-bucket by `at4` so Pass 3 is a single monotone sweep!
    let mut off = 0u32;
    for y in 0..256 {
        scratch.y_offsets[y] = off;
        off += scratch.y_counts[y];
        scratch.y_ends[y] = off;
    }
    scratch.bucketed.resize(total_cand, (0, 0));
    let mut write_pos = scratch.y_offsets;
    for &(at4, a, y) in &d_sites {
        let idx = write_pos[y as usize] as usize;
        write_pos[y as usize] += 1;
        scratch.bucketed[idx] = (at4, a);
    }
    for y in 0..256 {
        let s = scratch.y_offsets[y] as usize;
        let e = scratch.y_ends[y] as usize;
        if e - s > 1 {
            scratch.bucketed[s..e].sort_unstable_by_key(|&(d, _)| d);
        }
    }

    // Pass 3: resolve `at5 = Psi(at4)` in one linear pass over `max_runs`.
    // Because we iterate `max_runs` in strictly increasing `x` order, `at5` is emitted
    // ALREADY SORTED by `row`!
    out.sites.reserve(total_cand);
    let mut read_pos = scratch.y_offsets;
    next = base;
    x = 0;
    for &r in max_runs {
        let y = (r & 0xFF) as usize;
        let w = r >> 8;
        let end_fy = next[y] + w;
        while read_pos[y] < scratch.y_ends[y]
            && scratch.bucketed[read_pos[y] as usize].0 < end_fy
        {
            let (at4, a) = scratch.bucketed[read_pos[y] as usize];
            read_pos[y] += 1;
            debug_assert!(at4 >= next[y]);
            let at5 = x + (at4 - next[y]);
            if at5 == primary {
                out.primary_count = Some((a, y as u8));
            }
            out.sites.push(CountSite {
                row: at5,
                repeat_byte: a,
                count: y as u8,
            });
        }
        next[y] = end_fy;
        x += w;
    }
    debug_assert_eq!(out.sites.len(), total_cand);
    out.certified = true;
}

#[inline(always)]
fn diag_rank(slice: &[Diagonal], last: Diagonal, at: u32) -> u32 {
    let idx = slice.partition_point(|d| d.x + d.w <= at);
    if idx == slice.len() {
        last.y + last.w
    } else {
        let d = slice[idx];
        d.y + at.saturating_sub(d.x)
    }
}

#[inline(always)]
fn find_f_letter(base: &[u32; 256], counts: &[u32; 256], row: u32) -> u8 {
    // Binary search for the largest `y` with `base[y] <= row` and `counts[y] > 0`.
    let mut lo = 0usize;
    let mut hi = 256usize;
    while lo + 1 < hi {
        let mid = (lo + hi) >> 1;
        if base[mid] <= row {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    // If multiple empty buckets share `base[lo]`, walk back to the non-empty one.
    while counts[lo] == 0 {
        lo -= 1;
    }
    lo as u8
}
