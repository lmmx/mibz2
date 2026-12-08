//! RLE1 count edges of a bzip2 block, acquired in BWT row coordinates before inversion.
//!
//! A Rust port of the reference C++ in
//! docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/sparse_counts/
//! (sparse_counts.cpp), over the block's last column `ll` and `orig_ptr` as the shipped
//! `mtf::mtf` produces them.
//!
//! Coordinates. `ll[i]` is L at row i. The shipped walk starts at `orig_ptr`, moves by
//! Ψ (the L row i with LF(i) = row) and emits `L[Ψ(row)] = F[row]`. A run of L is a maximal
//! stretch of equal bytes in L order; its rows map by LF to a contiguous stretch of F rows
//! (its `dest`). An RLE1 count edge is reported as the L row of the count byte together with
//! its value, exactly the pair the reference reports.
//!
//! Algorithm (per occurring byte c): backward-search c⁴ (three extensions from c's F bucket),
//! take four Ψ moves from each row in the interval, discarding a row whose context reaches the
//! primary row (it crosses the physical start), and one more Ψ move to read the candidate count
//! byte. Link each candidate to the nearest following candidate within four positions; the
//! links form disjoint chains; accept greedily along each chain (a count, then nothing for the
//! next four encoded positions).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// first L row
    pub src: u32,
    /// first F row (LF of `src`)
    pub dest: u32,
    pub len: u32,
    pub sym: u8,
}

/// Maximal runs of `ll`, in L order (dest not yet assigned)
pub fn runs_from_column(ll: &[u8], runs: &mut Vec<Run>) {
    runs.clear();
    let n = ll.len();
    if n == 0 {
        return;
    }
    let mut start = 0usize;
    let mut cur = ll[0];
    for (i, &b) in ll.iter().enumerate().skip(1) {
        if b != cur {
            runs.push(Run {
                src: start as u32,
                dest: 0,
                len: (i - start) as u32,
                sym: cur,
            });
            start = i;
            cur = b;
        }
    }
    runs.push(Run {
        src: start as u32,
        dest: 0,
        len: (n - start) as u32,
        sym: cur,
    });
}

/// The run index: the runs in F order (byte, then L order), with their F rows assigned.
/// The runs of one byte are contiguous here and ascending in both `src` and `dest`.
pub struct Index {
    pub n: u32,
    pub primary: u32,
    pub runs: Vec<Run>,
    /// `dest` of each run in F order, for Ψ's search
    pub dests: Vec<u32>,
    /// `src` of each run in F order, for rank's search
    pub srcs: Vec<u32>,
    /// F bucket of each byte: rows first[c]..first[c+1]
    pub first: [u32; 257],
    /// runs of byte c: F-order run ids bucket[c]..bucket[c+1]
    pub bucket: [u32; 257],
}

impl Index {
    /// From L-order runs (dest ignored). O(r + 256).
    pub fn build(l_runs: &[Run], n: u32, primary: u32) -> Index {
        let mut rows = [0u32; 256];
        let mut nruns = [0u32; 256];
        for r in l_runs {
            rows[r.sym as usize] += r.len;
            nruns[r.sym as usize] += 1;
        }
        let mut first = [0u32; 257];
        let mut bucket = [0u32; 257];
        for c in 0..256 {
            first[c + 1] = first[c] + rows[c];
            bucket[c + 1] = bucket[c] + nruns[c];
        }
        let mut next_row = [0u32; 256];
        let mut next_run = [0u32; 256];
        next_row.copy_from_slice(&first[..256]);
        next_run.copy_from_slice(&bucket[..256]);
        let total = l_runs.len();
        let mut runs = vec![
            Run {
                src: 0,
                dest: 0,
                len: 0,
                sym: 0
            };
            total
        ];
        for r in l_runs {
            let c = r.sym as usize;
            let k = next_run[c] as usize;
            next_run[c] += 1;
            runs[k] = Run {
                dest: next_row[c],
                ..*r
            };
            next_row[c] += r.len;
        }
        let dests = runs.iter().map(|r| r.dest).collect();
        let srcs = runs.iter().map(|r| r.src).collect();
        Index {
            n,
            primary,
            runs,
            dests,
            srcs,
            first,
            bucket,
        }
    }

    /// C[c] + (occurrences of c in L rows < row): the backward-search endpoint
    #[inline]
    pub fn rank_end(&self, c: u8, row: u32) -> u32 {
        let lo = self.bucket[c as usize] as usize;
        let hi = self.bucket[c as usize + 1] as usize;
        let k = self.srcs[lo..hi].partition_point(|&s| s <= row);
        if k == 0 {
            return self.first[c as usize];
        }
        let r = &self.runs[lo + k - 1];
        r.dest + (row - r.src).min(r.len)
    }

    /// Ψ(row) and the byte read on that move, F[row]
    #[inline]
    pub fn psi(&self, row: u32) -> (u32, u8) {
        let k = self.dests.partition_point(|&d| d <= row) - 1;
        let r = &self.runs[k];
        (r.src + (row - r.dest), r.sym)
    }

    /// The run of L containing L row `row`, by its F-order id
    #[inline]
    pub fn l_run_of(&self, c: u8, row: u32) -> &Run {
        let lo = self.bucket[c as usize] as usize;
        let hi = self.bucket[c as usize + 1] as usize;
        let k = self.srcs[lo..hi].partition_point(|&s| s <= row);
        &self.runs[lo + k - 1]
    }
}

/// What acquisition reads: backward-search endpoints, Ψ with the byte it reads, and whether
/// an L row holds a byte (for certification)
pub trait Column {
    fn primary(&self) -> u32;
    fn bucket(&self, c: u8) -> (u32, u32);
    fn rank_end(&self, c: u8, row: u32) -> u32;
    fn psi(&self, row: u32) -> (u32, u8);
    /// L[row] == c (row < n)
    fn l_is(&self, row: u32, c: u8) -> bool;
    fn n(&self) -> u32;
}

impl Column for Index {
    #[inline]
    fn primary(&self) -> u32 {
        self.primary
    }
    #[inline]
    fn bucket(&self, c: u8) -> (u32, u32) {
        (self.first[c as usize], self.first[c as usize + 1])
    }
    #[inline]
    fn rank_end(&self, c: u8, row: u32) -> u32 {
        Index::rank_end(self, c, row)
    }
    #[inline]
    fn psi(&self, row: u32) -> (u32, u8) {
        Index::psi(self, row)
    }
    #[inline]
    fn l_is(&self, row: u32, c: u8) -> bool {
        let lo = self.bucket[c as usize] as usize;
        let hi = self.bucket[c as usize + 1] as usize;
        let k = self.srcs[lo..hi].partition_point(|&s| s <= row);
        k > 0 && {
            let r = &self.runs[lo + k - 1];
            row < r.src + r.len
        }
    }
    #[inline]
    fn n(&self) -> u32 {
        self.n
    }
}

/// The decoder's own Ψ table, as libbzip2's fast decoder and the shipped `bwt::build` define
/// it: `tt[j] = Ψ(j) << 8 | L[j]`. Within F bucket c the Ψ values ascend (stability), so
/// rank is a binary search of the bucket's slice and Ψ is one load: no index is built.
pub struct PsiTable<'a> {
    pub tt: &'a [u32],
    pub first: [u32; 257],
    pub primary: u32,
}

/// The table, built here because `TVector`'s contents are crate-private; its construction is
/// the shipped `bwt::build`'s, which the decoder already pays, and is never charged to the route
pub fn psi_table(ll: &[u8], tt: &mut Vec<u32>) -> [u32; 257] {
    let mut first = [0u32; 257];
    for &b in ll {
        first[b as usize + 1] += 1;
    }
    for c in 0..256 {
        first[c + 1] += first[c];
    }
    let mut next = [0u32; 256];
    next.copy_from_slice(&first[..256]);
    tt.clear();
    tt.resize(ll.len(), 0);
    for (i, &b) in ll.iter().enumerate() {
        tt[i] |= b as u32;
        let d = next[b as usize] as usize;
        next[b as usize] += 1;
        tt[d] |= (i as u32) << 8;
    }
    first
}

impl Column for PsiTable<'_> {
    #[inline]
    fn primary(&self) -> u32 {
        self.primary
    }
    #[inline]
    fn bucket(&self, c: u8) -> (u32, u32) {
        (self.first[c as usize], self.first[c as usize + 1])
    }
    #[inline]
    fn rank_end(&self, c: u8, row: u32) -> u32 {
        let (lo, hi) = (
            self.first[c as usize] as usize,
            self.first[c as usize + 1] as usize,
        );
        lo as u32 + self.tt[lo..hi].partition_point(|&e| (e >> 8) < row) as u32
    }
    #[inline]
    fn psi(&self, row: u32) -> (u32, u8) {
        let to = self.tt[row as usize] >> 8;
        (to, self.tt[to as usize] as u8)
    }
    #[inline]
    fn l_is(&self, row: u32, c: u8) -> bool {
        self.tt[row as usize] as u8 == c
    }
    #[inline]
    fn n(&self) -> u32 {
        self.tt.len() as u32
    }
}

#[derive(Clone, Copy, Default)]
struct Candidate {
    /// F row reached after four Ψ moves (position t)
    row: u32,
    /// L row of the candidate count byte (Ψ(row))
    after: u32,
    sym: u8,
    next: u32,
    distance: u32,
    incoming: bool,
}

const NONE: u32 = u32::MAX;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// cyclic occurrences of x⁴, summed over x
    pub cyclic: u64,
    /// candidates whose context does not cross the physical start
    pub physical: u64,
    pub links: u64,
    pub chains: u64,
    pub psi_steps: u64,
    pub rank_queries: u64,
    pub counts: u64,
    /// counts whose value is not 1 (output weight differs from a literal's)
    pub nonunit: u64,
    /// boundaries a non-unit count adds inside an original L run (r̂ − r contribution)
    pub extra_gaps: u64,
    /// Σ count values (decoded bytes added by the counts)
    pub count_sum: u64,
    /// (L row of the count byte, value), sorted by row
    pub count_edges: Vec<(u32, u8)>,
}

#[derive(Debug)]
pub enum Fault {
    QuartInterval,
    TwoPreceding,
    CandidateCycle,
    DestinationLabel,
}

/// Acquire the count edges. `scratch` is reused across blocks.
pub fn acquire<X: Column>(ix: &X, scratch: &mut Vec<u32>) -> Result<Report, Fault> {
    let _ = scratch;
    let mut rep = Report::default();
    let mut items: Vec<Candidate> = Vec::new();
    for c in 0..=255u8 {
        let (mut lo, mut hi) = ix.bucket(c);
        if lo == hi {
            continue;
        }
        let mut power = 2;
        while power <= 4 && lo < hi {
            lo = ix.rank_end(c, lo);
            hi = ix.rank_end(c, hi);
            rep.rank_queries += 2;
            power += 1;
        }
        if lo >= hi {
            continue;
        }
        rep.cyclic += (hi - lo) as u64;
        'rows: for x in lo..hi {
            let mut row = x;
            for _ in 0..4 {
                let (to, sym) = ix.psi(row);
                rep.psi_steps += 1;
                if sym != c {
                    return Err(Fault::QuartInterval);
                }
                row = to;
                if row == ix.primary() {
                    continue 'rows;
                }
            }
            let (after, sym) = ix.psi(row);
            rep.psi_steps += 1;
            items.push(Candidate {
                row,
                after,
                sym,
                next: NONE,
                distance: 0,
                incoming: false,
            });
        }
    }
    rep.physical = items.len() as u64;
    items.sort_unstable_by_key(|c| c.row);
    for i in 0..items.len() {
        let mut row = items[i].after;
        let mut distance = 1u32;
        while distance <= 4 && row != ix.primary() {
            if let Ok(j) = items.binary_search_by_key(&row, |c| c.row) {
                if items[j].incoming {
                    return Err(Fault::TwoPreceding);
                }
                items[j].incoming = true;
                items[i].next = j as u32;
                items[i].distance = distance;
                rep.links += 1;
                break;
            }
            if distance < 4 {
                row = ix.psi(row).0;
                rep.psi_steps += 1;
            }
            distance += 1;
        }
    }
    let mut processed = 0usize;
    for start in 0..items.len() {
        if items[start].incoming {
            continue;
        }
        rep.chains += 1;
        let mut cooldown = 0u32;
        let mut i = start as u32;
        while i != NONE {
            let it = items[i as usize];
            processed += 1;
            if processed > items.len() {
                return Err(Fault::CandidateCycle);
            }
            if cooldown == 0 {
                rep.counts += 1;
                rep.count_sum += it.sym as u64;
                if it.sym != 1 {
                    rep.nonunit += 1;
                }
                rep.count_edges.push((it.after, it.sym));
                cooldown = 5;
            }
            cooldown = cooldown.saturating_sub(it.distance);
            i = it.next;
        }
    }
    if processed != items.len() {
        return Err(Fault::CandidateCycle);
    }
    rep.count_edges.sort_unstable();
    certify(ix, &mut rep)?;
    Ok(rep)
}

/// r̂ = r certification: label each L row by (byte, output weight) with a literal weighing 1
/// and a count weighing its value. Count the boundaries the weighted labels add inside the
/// original L runs; zero means the weighted column has exactly the runs of L.
fn certify<X: Column>(ix: &X, rep: &mut Report) -> Result<(), Fault> {
    let edges = &rep.count_edges;
    let n = ix.n();
    let mut gaps = 0u64;
    for (i, &(row, byte)) in edges.iter().enumerate() {
        if byte == 1 {
            continue;
        }
        if !ix.l_is(row, byte) {
            return Err(Fault::DestinationLabel);
        }
        if row > 0 && ix.l_is(row - 1, byte) && (i == 0 || edges[i - 1].0 != row - 1) {
            gaps += 1;
        }
        if row + 1 < n
            && ix.l_is(row + 1, byte)
            && (i + 1 == edges.len() || edges[i + 1].0 != row + 1)
        {
            gaps += 1;
        }
    }
    rep.extra_gaps = gaps;
    Ok(())
}

/// Reference: the full Ψ walk from the primary row over a dense table, parsing RLE1 tokens in
/// text order. Returns the pre-RLE1 bytes and the exact (L row of count byte, value) pairs,
/// sorted. None if the column is not one LF orbit.
pub fn reference(ix: &Index) -> Option<(Vec<u8>, Vec<(u32, u8)>)> {
    let n = ix.n as usize;
    let mut inverse = vec![0u64; n];
    for r in &ix.runs {
        for j in 0..r.len {
            inverse[(r.dest + j) as usize] = ((r.src + j) as u64) << 8 | r.sym as u64;
        }
    }
    let mut row = ix.primary as usize;
    let mut out = Vec::with_capacity(n);
    let mut exact = Vec::new();
    let (mut prev, mut streak) = (-1i32, 0u32);
    for j in 0..n {
        if row == ix.primary as usize && j > 0 {
            return None;
        }
        let m = inverse[row];
        row = (m >> 8) as usize;
        let sym = (m & 255) as u8;
        out.push(sym);
        if streak == 4 {
            exact.push((row as u32, sym));
            prev = -1;
            streak = 0;
        } else {
            streak = if sym as i32 == prev { streak + 1 } else { 1 };
            prev = sym as i32;
        }
    }
    if row != ix.primary as usize {
        return None;
    }
    exact.sort_unstable();
    Some((out, exact))
}
