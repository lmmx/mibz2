#![forbid(unsafe_code)]

/// One cyclic RLE1 count-candidate row r in D = Psi^4(union_a I(aaaa)).
/// At row r: L[r] == rep_byte (the repeated letter a), F[r] == count_byte (the candidate count).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountCandidate {
    pub row: u32,
    pub rep_byte: u8,
    pub count_byte: u8,
}

#[derive(Clone, Copy, Debug)]
struct DiagRun {
    start: u32,
    len: u32,
    before: u32,
}

/// Reusable scratch for diagonal-only sparse count-candidate discovery from `Runs::records()`.
#[derive(Default)]
pub struct CountFinder {
    diag_runs: Vec<Vec<DiagRun>>,
    targets: Vec<Vec<u32>>,
}

impl CountFinder {
    pub fn new() -> Self {
        Self {
            diag_runs: vec![Vec::new(); 256],
            targets: vec![Vec::new(); 256],
        }
    }

    #[inline]
    fn rank_diag(runs: &[DiagRun], before_bucket: u32, y: u32) -> u32 {
        let idx = runs.partition_point(|r| r.start < y);
        if idx == 0 {
            before_bucket
        } else {
            let r = &runs[idx - 1];
            r.before + r.len.min(y - r.start)
        }
    }

    #[inline]
    fn select_diag(runs: &[DiagRun], k: u32) -> u32 {
        let idx = runs.partition_point(|r| r.before + r.len <= k);
        let r = &runs[idx];
        debug_assert!(k >= r.before && k < r.before + r.len);
        r.start + (k - r.before)
    }

    #[inline]
    fn f_byte_at(col: &[u32; 257], row: u32) -> u8 {
        let idx = col.partition_point(|&c| c <= row);
        (idx - 1) as u8
    }

    /// Acquire all cyclic count candidates D = Psi^4(union_a I(aaaa)), sorted by `row`,
    /// directly from MTF `Runs` records (`byte << 8 | len`) without materialising dense L or LF.
    /// Also returns `(counts, n, diag_run_count)`.
    pub fn find_from_records(
        &mut self,
        records: &[u16],
        out: &mut Vec<CountCandidate>,
    ) -> ([u32; 256], u32, usize) {
        // Pass 1: byte histogram (already computed by mibz2::runs::front, repeated here only because
        // Runs::counts is crate-private outside --features ideal-mtf).
        let mut counts = [0u32; 256];
        for &rec in records {
            counts[(rec >> 8) as usize] += u32::from(rec & 0xFF);
        }
        let (n, diag) = self.find_from_records_with_counts(records, &counts, out);
        (counts, n, diag)
    }

    /// Pass 2+3 only: acquire all cyclic count candidates D = Psi^4(union_a I(aaaa)) given an
    /// already-paid byte histogram `counts`.
    pub fn find_from_records_with_counts(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        out: &mut Vec<CountCandidate>,
    ) -> (u32, usize) {
        out.clear();
        if self.diag_runs.len() != 256 {
            self.diag_runs = vec![Vec::new(); 256];
            self.targets = vec![Vec::new(); 256];
        }
        let mut col = [0u32; 257];
        for a in 0..256 {
            col[a + 1] = col[a] + counts[a];
        }
        let n = col[256];
        if n < 4 {
            return (n, 0);
        }

        for a in 0..256 {
            self.diag_runs[a].clear();
        }

        // Pass 2: collect ONLY diagonal runs using a monotonic F-bucket cursor `cur_f`.
        // Since `pos` sweeps 0..n monotonically, [pos, pos+w) lies inside [col[cur_f], col[cur_f+1])
        // for 99.98% of records, reducing diagonal detection to a single `a == cur_f` compare
        // and capturing `before_bucket[cur_f] = seen[cur_f]` exactly once per non-empty bucket!
        let mut seen = [0u32; 256];
        let mut before_bucket = [0u32; 256];
        let mut pos = 0u32;
        let mut cur_f = 0usize;
        while cur_f < 255 && col[cur_f + 1] == 0 {
            cur_f += 1;
        }
        let mut cur_hi = col[cur_f + 1];

        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            let end = pos + w;
            let cur = seen[a];
            if end <= cur_hi {
                // Fast path (99.98% of records): entire run sits inside F-bucket `cur_f`.
                if a == cur_f {
                    self.diag_runs[a].push(DiagRun {
                        start: pos,
                        len: w,
                        before: cur,
                    });
                }
            } else {
                // Rare path (at most 256 bucket-boundary crossings per block):
                let lo_a = col[a];
                let hi_a = col[a + 1];
                let cross_overlap = end > lo_a && pos < hi_a;
                while cur_f < 255 && end > cur_hi {
                    if a == cur_f && !cross_overlap {
                        // unreachable since pos < cur_hi == hi_a and end > cur_hi > lo_a
                    }
                    cur_f += 1;
                    // Byte `cur_f` starts at `col[cur_f] = cur_hi`; if `a == cur_f`, account for
                    // the prefix of this run strictly before `col[cur_f]`.
                    before_bucket[cur_f] = if a == cur_f {
                        cur + (cur_hi - pos)
                    } else {
                        seen[cur_f]
                    };
                    cur_hi = col[cur_f + 1];
                }
                if cross_overlap {
                    self.diag_runs[a].push(DiagRun {
                        start: pos,
                        len: w,
                        before: cur,
                    });
                }
            }
            seen[a] = cur + w;
            pos = end;
        }

        let mut diag_run_count = 0usize;
        let mut remaining_targets = 0usize;
        let mut next_target = [u32::MAX; 256];
        let mut target_cursor = [0usize; 256];

        for a in 0..256 {
            let runs = &self.diag_runs[a];
            diag_run_count += runs.len();
            self.targets[a].clear();
            if runs.is_empty() {
                continue;
            }
            let lo0 = col[a];
            let hi0 = col[a + 1];
            let bb = before_bucket[a];

            // Compute I(a^2), I(a^3), I(a^4) purely via diagonal rank queries.
            let mut lo = lo0;
            let mut hi = hi0;
            for _ in 0..3 {
                lo = lo0 + Self::rank_diag(runs, bb, lo);
                hi = lo0 + Self::rank_diag(runs, bb, hi);
                if lo == hi {
                    break;
                }
            }
            if lo == hi {
                continue;
            }

            // Propagate every r0 in I(a^4) forward 3 steps via diagonal select: r3 = Psi^3(r0) in I(a).
            // Because Psi is strictly monotone on I(a), the resulting target ranks (r3 - col[a]) are sorted!
            let t = &mut self.targets[a];
            t.reserve((hi - lo) as usize);
            for r0 in lo..hi {
                let r1 = Self::select_diag(runs, r0 - lo0);
                let r2 = Self::select_diag(runs, r1 - lo0);
                let r3 = Self::select_diag(runs, r2 - lo0);
                t.push(r3 - lo0);
            }
            next_target[a] = t[0];
            remaining_targets += t.len();
        }

        if remaining_targets == 0 {
            return (n, diag_run_count);
        }

        // Pass 3 (only if block has >= 1 candidate): resolve r4 = select_a(r3 - col[a]) in one
        // early-stopping linear pass over records.
        seen = [0u32; 256];
        pos = 0;
        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            let cur = seen[a];
            let nxt = cur + w;
            if nxt > next_target[a] {
                let t = &self.targets[a];
                let mut idx = target_cursor[a];
                while idx < t.len() && t[idx] < nxt {
                    let row = pos + (t[idx] - cur);
                    out.push(CountCandidate {
                        row,
                        rep_byte: a as u8,
                        count_byte: Self::f_byte_at(&col, row),
                    });
                    idx += 1;
                    remaining_targets -= 1;
                }
                target_cursor[a] = idx;
                next_target[a] = if idx < t.len() { t[idx] } else { u32::MAX };
                if remaining_targets == 0 {
                    break;
                }
            }
            seen[a] = nxt;
            pos += w;
        }
        debug_assert_eq!(remaining_targets, 0);
        // Because Pass 3 visits records in ascending `pos` order, `out` is already sorted by `row`!
        debug_assert!(out.windows(2).all(|w| w[0].row < w[1].row));
        (n, diag_run_count)
    }

    /// Dense-column fallback for non-`takes_runs` blocks (where `mtf::mtf` produced `l: &[u8]`).
    pub fn find_from_column(
        &mut self,
        l: &[u8],
        counts: &[u32; 256],
        out: &mut Vec<CountCandidate>,
    ) {
        out.clear();
        if self.diag_runs.len() != 256 {
            self.diag_runs = vec![Vec::new(); 256];
            self.targets = vec![Vec::new(); 256];
        }
        let mut col = [0u32; 257];
        for a in 0..256 {
            col[a + 1] = col[a] + counts[a];
        }
        let n = col[256];
        if n < 4 {
            return;
        }
        for a in 0..256 {
            self.diag_runs[a].clear();
        }
        let mut seen = [0u32; 256];
        let mut before_bucket = [0u32; 256];
        let mut i = 0usize;
        while i < l.len() {
            let a = l[i] as usize;
            let mut j = i + 1;
            while j < l.len() && l[j] == a as u8 {
                j += 1;
            }
            let pos = i as u32;
            let w = (j - i) as u32;
            let lo = col[a];
            let hi = col[a + 1];
            let cur = seen[a];
            if pos < lo {
                before_bucket[a] += (lo - pos).min(w);
            }
            if pos + w > lo && pos < hi {
                self.diag_runs[a].push(DiagRun {
                    start: pos,
                    len: w,
                    before: cur,
                });
            }
            seen[a] = cur + w;
            i = j;
        }
        let mut remaining_targets = 0usize;
        let mut next_target = [u32::MAX; 256];
        let mut target_cursor = [0usize; 256];
        for a in 0..256 {
            let runs = &self.diag_runs[a];
            self.targets[a].clear();
            if runs.is_empty() {
                continue;
            }
            let lo0 = col[a];
            let hi0 = col[a + 1];
            let bb = before_bucket[a];
            let mut lo = lo0;
            let mut hi = hi0;
            for _ in 0..3 {
                lo = lo0 + Self::rank_diag(runs, bb, lo);
                hi = lo0 + Self::rank_diag(runs, bb, hi);
                if lo == hi {
                    break;
                }
            }
            if lo == hi {
                continue;
            }
            let t = &mut self.targets[a];
            for r0 in lo..hi {
                let r1 = Self::select_diag(runs, r0 - lo0);
                let r2 = Self::select_diag(runs, r1 - lo0);
                let r3 = Self::select_diag(runs, r2 - lo0);
                t.push(r3 - lo0);
            }
            next_target[a] = t[0];
            remaining_targets += t.len();
        }
        if remaining_targets == 0 {
            return;
        }
        seen = [0u32; 256];
        for (pos, &b) in l.iter().enumerate() {
            let a = b as usize;
            let cur = seen[a];
            if cur == next_target[a] {
                let row = pos as u32;
                out.push(CountCandidate {
                    row,
                    rep_byte: b,
                    count_byte: Self::f_byte_at(&col, row),
                });
                let idx = target_cursor[a] + 1;
                target_cursor[a] = idx;
                next_target[a] = if idx < self.targets[a].len() {
                    self.targets[a][idx]
                } else {
                    u32::MAX
                };
                remaining_targets -= 1;
                if remaining_targets == 0 {
                    break;
                }
            }
            seen[a] = cur + 1;
        }
    }
}
