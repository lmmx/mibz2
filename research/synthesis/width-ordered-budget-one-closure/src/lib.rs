#![forbid(unsafe_code)]

pub mod dense_oracle;
pub mod evaluator;
pub mod frozen_ref;

use mibz2::block::Symbols;

pub const NONE: u32 = u32::MAX;

/// A run in the BWT last column `L`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub sym: u8,
    pub len: u32,
}

/// Convert bzip2 MTF/RLE2 `Symbols` directly into L-runs without materialising the full L array.
pub fn symbols_to_runs(b: &Symbols) -> (Vec<Run>, u32) {
    let mut mtf = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        mtf[i] = i as u8;
        i += 1;
    }
    let mut runs: Vec<Run> = Vec::with_capacity(b.syms.len() / 2 + 16);
    let mut total: u32 = 0;
    let syms = &b.syms;
    let mut idx = 0usize;
    let len = syms.len();
    while idx < len {
        let s = syms[idx];
        if s == b.eob {
            break;
        }
        if s <= 1 {
            // RUNA (0) / RUNB (1) bijective base-2 run of mtf[0].
            let mut run_len: u32 = 0;
            let mut weight: u32 = 1;
            while idx < len && syms[idx] <= 1 {
                run_len += (syms[idx] as u32 + 1) * weight;
                weight <<= 1;
                idx += 1;
            }
            let sym = b.seq_to_unseq[mtf[0] as usize];
            if let Some(last) = runs.last_mut() {
                if last.sym == sym {
                    last.len += run_len;
                } else {
                    runs.push(Run { sym, len: run_len });
                }
            } else {
                runs.push(Run { sym, len: run_len });
            }
            total += run_len;
        } else {
            let pos = (s - 1) as usize;
            let val = mtf[pos];
            mtf.copy_within(0..pos, 1);
            mtf[0] = val;
            let sym = b.seq_to_unseq[val as usize];
            if let Some(last) = runs.last_mut() {
                if last.sym == sym {
                    last.len += 1;
                } else {
                    runs.push(Run { sym, len: 1 });
                }
            } else {
                runs.push(Run { sym, len: 1 });
            }
            total += 1;
            idx += 1;
        }
    }
    (runs, total)
}

/// Convert an explicit L byte slice into runs.
pub fn bytes_to_runs(l: &[u8]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for &c in l {
        if let Some(last) = runs.last_mut() {
            if last.sym == c {
                last.len += 1;
                continue;
            }
        }
        runs.push(Run { sym: c, len: 1 });
    }
    runs
}

/// Straight-line grammar book: symbols 0..255 are literal bytes; >= 256 are binary pairs.
#[derive(Clone, Debug)]
pub struct Book {
    pub left: Vec<u32>,
    pub right: Vec<u32>,
    pub len: Vec<u32>,
    /// Width at which the product was formed (0 for literal bytes, >=1 for binary rules).
    pub width: Vec<u32>,
}

impl Book {
    pub fn new(cap_rules: usize) -> Self {
        let mut left = Vec::with_capacity(256 + cap_rules);
        let mut right = Vec::with_capacity(256 + cap_rules);
        let mut len = Vec::with_capacity(256 + cap_rules);
        let mut width = Vec::with_capacity(256 + cap_rules);
        for c in 0u32..256 {
            left.push(c);
            right.push(NONE);
            len.push(1);
            width.push(0);
        }
        Self {
            left,
            right,
            len,
            width,
        }
    }

    #[inline]
    pub fn pair(&mut self, a: u32, b: u32, w: u32) -> u32 {
        let id = self.left.len() as u32;
        self.left.push(a);
        self.right.push(b);
        self.len.push(self.len[a as usize] + self.len[b as usize]);
        self.width.push(w);
        id
    }

    #[inline]
    pub fn word_len(&self, id: u32) -> u32 {
        self.len[id as usize]
    }

    #[inline]
    pub fn num_rules(&self) -> usize {
        self.left.len() - 256
    }

    /// Iterative expansion of `root` into `out` (avoids recursion overflow on deep chains).
    pub fn spell(&self, root: u32, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(self.len[root as usize] as usize);
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        stack.push(root);
        while let Some(id) = stack.pop() {
            if id < 256 {
                out.push(id as u8);
            } else {
                let idx = id as usize;
                stack.push(self.right[idx]);
                stack.push(self.left[idx]);
            }
        }
    }

    /// Append expansion of `root` onto `out` using a caller-owned stack.
    #[inline]
    pub fn spell_append(&self, root: u32, stack: &mut Vec<u32>, out: &mut Vec<u8>) {
        if root < 256 {
            out.push(root as u8);
            return;
        }
        stack.push(root);
        while let Some(id) = stack.pop() {
            if id < 256 {
                out.push(id as u8);
            } else {
                let idx = id as usize;
                stack.push(self.right[idx]);
                stack.push(self.left[idx]);
            }
        }
    }
}

/// Initial F-bucket vertex in strip coordinates.
#[derive(Clone, Copy, Debug)]
pub struct BucketInit {
    pub l_lo: u32,
    pub l_hi: u32,
    pub f_lo: u32,
    pub f_hi: u32,
    pub w: u32,
    pub sym: u8,
}

/// O(r) refined strip representation of a marked BWT column (no O(n) rank arrays or bitmaps).
#[derive(Clone, Debug)]
pub struct RefinedColumn {
    pub n: u32,
    pub p: u32,
    /// Number of refined strips `r`.
    pub r: usize,
    /// L-index of the unique protected strip (which has width 1 and starts at `p`).
    pub p_strip: u32,
    /// L-order strip start positions, length `r + 1`, `l_pos[r] == n`.
    pub l_pos: Vec<u32>,
    /// F-order strip start positions, length `r + 1`, `f_pos[r] == n`.
    pub f_pos: Vec<u32>,
    /// Map L-strip index `i` -> F-strip index `j`.
    pub l_to_f: Vec<u32>,
    /// Map F-strip index `j` -> L-strip index `i`.
    pub f_to_l: Vec<u32>,
    /// Initial F-buckets in strip coordinates.
    pub buckets: Vec<BucketInit>,
}

impl RefinedColumn {
    pub fn from_runs(runs: &[Run], n: u32, p: u32) -> Self {
        assert!(n > 0 && p < n);
        let mut counts = [0u32; 256];
        let mut check_n = 0u32;
        for &run in runs {
            counts[run.sym as usize] += run.len;
            check_n += run.len;
        }
        assert_eq!(check_n, n);

        // Build non-empty F-buckets.
        let mut bucket_end = Vec::with_capacity(256);
        let mut bucket_sym = Vec::with_capacity(256);
        let mut f_sym_offset = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 {
            if counts[c] > 0 {
                f_sym_offset[c] = acc;
                acc += counts[c];
                bucket_end.push(acc);
                bucket_sym.push(c as u8);
            }
        }
        let num_buckets = bucket_end.len();

        // Refine L-runs at F-bucket boundaries and at p (singleton strip at p).
        let est_r = runs.len() + num_buckets + 4;
        let mut l_pos = Vec::with_capacity(est_r + 1);
        let mut l_sym = Vec::with_capacity(est_r);
        let mut strip_counts = [0u32; 256];
        let mut l_bucket_hi = vec![0u32; num_buckets];

        let mut i = 0u32;
        let mut h = 0usize;
        let mut p_strip = NONE;

        for &run in runs {
            let mut rem = run.len;
            while rem > 0 {
                while bucket_end[h] <= i {
                    l_bucket_hi[h] = l_pos.len() as u32;
                    h += 1;
                }
                let mut k = rem.min(bucket_end[h] - i);
                if i == p {
                    k = 1;
                    p_strip = l_pos.len() as u32;
                } else if i < p {
                    k = k.min(p - i);
                }
                l_pos.push(i);
                l_sym.push(run.sym);
                strip_counts[run.sym as usize] += 1;
                i += k;
                rem -= k;
            }
        }
        assert_eq!(i, n);
        assert_ne!(p_strip, NONE);
        while h < num_buckets {
            l_bucket_hi[h] = l_pos.len() as u32;
            h += 1;
        }
        let r = l_pos.len();
        l_pos.push(n);

        // Compute F-order strip indices and F-strip start positions in O(r).
        let mut f_strip_start = [0u32; 256];
        let mut f_acc = 0u32;
        for c in 0..256 {
            f_strip_start[c] = f_acc;
            f_acc += strip_counts[c];
        }
        assert_eq!(f_acc as usize, r);

        let mut f_cursor = f_strip_start;
        let mut l_to_f = vec![0u32; r];
        let mut f_to_l = vec![0u32; r];
        let mut f_widths = vec![0u32; r];

        for s in 0..r {
            let c = l_sym[s] as usize;
            let fj = f_cursor[c];
            f_cursor[c] += 1;
            l_to_f[s] = fj;
            f_to_l[fj as usize] = s as u32;
            f_widths[fj as usize] = l_pos[s + 1] - l_pos[s];
        }

        let mut f_pos = Vec::with_capacity(r + 1);
        let mut fp = 0u32;
        for &w in &f_widths {
            f_pos.push(fp);
            fp += w;
        }
        assert_eq!(fp, n);
        f_pos.push(n);

        let mut buckets = Vec::with_capacity(num_buckets);
        let mut prev_l_hi = 0u32;
        for bi in 0..num_buckets {
            let sym = bucket_sym[bi];
            let l_lo = prev_l_hi;
            let l_hi = l_bucket_hi[bi];
            prev_l_hi = l_hi;
            let f_lo = f_strip_start[sym as usize];
            let f_hi = f_lo + strip_counts[sym as usize];
            let w = counts[sym as usize];
            debug_assert_eq!(l_pos[l_hi as usize] - l_pos[l_lo as usize], w);
            debug_assert_eq!(f_pos[f_hi as usize] - f_pos[f_lo as usize], w);
            buckets.push(BucketInit {
                l_lo,
                l_hi,
                f_lo,
                f_hi,
                w,
                sym,
            });
        }

        Self {
            n,
            p,
            r,
            p_strip,
            l_pos,
            f_pos,
            l_to_f,
            f_to_l,
            buckets,
        }
    }

    #[inline]
    pub fn strip_width(&self, s: u32) -> u32 {
        let i = s as usize;
        self.l_pos[i + 1] - self.l_pos[i]
    }

    pub fn memory_bytes(&self) -> usize {
        (self.l_pos.len() + self.f_pos.len() + self.l_to_f.len() + self.f_to_l.len()) * 4
            + self.buckets.len() * std::mem::size_of::<BucketInit>()
    }
}

/// A live vertex in the 1-core (or partial width-truncated 1-core).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreVertex {
    pub l_lo: u32,
    pub l_hi: u32,
    pub f_lo: u32,
    pub f_hi: u32,
    pub l_start: u32,
    pub f_start: u32,
    pub w: u32,
    pub word: u32,
}

/// Width-band breakdown: [w==1, 2..=3, 4..=7, 8..=15, 16..=63, >=64].
pub const NUM_BANDS: usize = 6;
pub const BAND_LABELS: [&str; NUM_BANDS] =
    ["w=1", "w=2..3", "w=4..7", "w=8..15", "w=16..63", "w>=64"];

#[inline]
pub fn width_band(w: u32) -> usize {
    match w {
        0 | 1 => 0,
        2..=3 => 1,
        4..=7 => 2,
        8..=15 => 3,
        16..=63 => 4,
        _ => 5,
    }
}

#[derive(Clone, Debug, Default)]
pub struct WocMetrics {
    pub initial_strips: u64,
    pub initial_buckets: u64,
    pub initial_bucket_scans: u64,
    pub initial_bucket_cuts: u64,
    pub chains_contracted: u64,
    pub chain_max_len: u64,
    pub chains_skipped_scan: u64,
    pub chains_scanned: u64,
    pub chain_scans: u64,
    pub chain_cuts: u64,
    pub total_scans: u64,
    pub total_cuts: u64,
    pub smooth: u64,
    pub direct_to_core: u64,
    pub vertices: u64,
    pub edges: u64,
    pub mass: u64,
    pub peak_active_vertices: u64,
    pub working_bytes: u64,
    // Width-stratified metrics per band:
    pub band_init_strips: [u64; NUM_BANDS],
    pub band_smooth: [u64; NUM_BANDS],
    pub band_chains: [u64; NUM_BANDS],
    pub band_chain_scans: [u64; NUM_BANDS],
    pub band_chain_cuts: [u64; NUM_BANDS],
    pub band_core_vertices: [u64; NUM_BANDS],
    pub band_core_edges_l: [u64; NUM_BANDS],
    pub band_core_mass: [u64; NUM_BANDS],
}

impl WocMetrics {
    pub fn add(&mut self, o: &Self) {
        self.initial_strips += o.initial_strips;
        self.initial_buckets += o.initial_buckets;
        self.initial_bucket_scans += o.initial_bucket_scans;
        self.initial_bucket_cuts += o.initial_bucket_cuts;
        self.chains_contracted += o.chains_contracted;
        self.chain_max_len = self.chain_max_len.max(o.chain_max_len);
        self.chains_skipped_scan += o.chains_skipped_scan;
        self.chains_scanned += o.chains_scanned;
        self.chain_scans += o.chain_scans;
        self.chain_cuts += o.chain_cuts;
        self.total_scans += o.total_scans;
        self.total_cuts += o.total_cuts;
        self.smooth += o.smooth;
        self.direct_to_core += o.direct_to_core;
        self.vertices += o.vertices;
        self.edges += o.edges;
        self.mass += o.mass;
        self.peak_active_vertices = self.peak_active_vertices.max(o.peak_active_vertices);
        self.working_bytes = self.working_bytes.max(o.working_bytes);
        for b in 0..NUM_BANDS {
            self.band_init_strips[b] += o.band_init_strips[b];
            self.band_smooth[b] += o.band_smooth[b];
            self.band_chains[b] += o.band_chains[b];
            self.band_chain_scans[b] += o.band_chain_scans[b];
            self.band_chain_cuts[b] += o.band_chain_cuts[b];
            self.band_core_vertices[b] += o.band_core_vertices[b];
            self.band_core_edges_l[b] += o.band_core_edges_l[b];
            self.band_core_mass[b] += o.band_core_mass[b];
        }
    }
}

/// Output of width-ordered budget-1 closure (`w >= w_min`; `w_min = 1` gives the exact 1-core).
#[derive(Clone, Debug)]
pub struct WocResult {
    pub core: Vec<CoreVertex>,
    pub book: Book,
    pub metrics: WocMetrics,
    /// True if a non-protected cycle of equal-width strips was detected (non-primitive input).
    pub closed_cycle: bool,
}

#[derive(Clone, Copy)]
struct ActiveVertex {
    l_lo: u32,
    l_hi: u32,
    f_lo: u32,
    f_hi: u32,
    word: u32,
    alive: bool,
}

/// Width-ordered budget-1 closure on a `RefinedColumn`.
///
/// Processes widths strictly descending from `max_strip_width` down to `w_min` (>= 1).
/// When `w_min == 1`, returns the exact canonical 1-core `K_1` (zero rank calls, zero bitmaps,
/// zero pending match queue, zero duplicate offers, O(r) memory).
pub fn run_woc1(col: &RefinedColumn, w_min: u32) -> WocResult {
    assert!(w_min >= 1);
    let r = col.r;
    let l_pos = &col.l_pos;
    let f_pos = &col.f_pos;
    let f_to_l = &col.f_to_l;
    let p_strip = col.p_strip;

    let mut book = Book::new(r);
    let mut metrics = WocMetrics {
        initial_strips: r as u64,
        initial_buckets: col.buckets.len() as u64,
        ..Default::default()
    };

    // Per-strip owner arrays (size r, NOT n!).
    let mut l_owner = vec![NONE; r];
    let mut f_owner = vec![NONE; r];
    let mut active: Vec<ActiveVertex> = Vec::with_capacity(r / 2 + 64);
    let mut core: Vec<CoreVertex> = Vec::with_capacity(r / 3 + 64);

    // Helper: place a coincidence-free vertex either directly into `core` (if deg_L>1 && deg_F>1)
    // or into `active` + owner slot(s) (if deg_L==1 or deg_F==1).
    let register_piece = |l_lo: u32,
                          l_hi: u32,
                          f_lo: u32,
                          f_hi: u32,
                          w: u32,
                          word: u32,
                          active: &mut Vec<ActiveVertex>,
                          l_owner: &mut [u32],
                          f_owner: &mut [u32],
                          core: &mut Vec<CoreVertex>,
                          metrics: &mut WocMetrics| {
        let deg_l = l_hi - l_lo;
        let deg_f = f_hi - f_lo;
        if deg_l > 1 && deg_f > 1 {
            // Cannot participate in any budget-1 full match at any width: goes straight to K_1!
            metrics.direct_to_core += 1;
            core.push(CoreVertex {
                l_lo,
                l_hi,
                f_lo,
                f_hi,
                l_start: l_pos[l_lo as usize],
                f_start: f_pos[f_lo as usize],
                w,
                word,
            });
            return;
        }
        let id = active.len() as u32;
        active.push(ActiveVertex {
            l_lo,
            l_hi,
            f_lo,
            f_hi,
            word,
            alive: true,
        });
        if deg_l == 1 {
            l_owner[l_lo as usize] = id;
        }
        if deg_f == 1 {
            let s = f_to_l[f_lo as usize];
            f_owner[s as usize] = id;
        }
    };

    // Helper: two-pointer coincidence scan on [l_lo..l_hi) vs [f_lo..f_hi), splitting into
    // coincidence-free sub-vertices. Returns (scans, cuts).
    let split_coincidences = |l_lo: u32,
                              l_hi: u32,
                              f_lo: u32,
                              f_hi: u32,
                              w: u32,
                              word: u32,
                              emit_unsplit_to_core: bool,
                              active: &mut Vec<ActiveVertex>,
                              l_owner: &mut [u32],
                              f_owner: &mut [u32],
                              core: &mut Vec<CoreVertex>,
                              metrics: &mut WocMetrics|
     -> (u64, u64) {
        let base_l = l_pos[l_lo as usize];
        let base_f = f_pos[f_lo as usize];
        let mut u = l_lo + 1;
        let mut h = f_lo + 1;
        let mut cur_l = l_lo;
        let mut cur_f = f_lo;
        let mut scans = 0u64;
        let mut cuts = 0u64;
        while u < l_hi && h < f_hi {
            scans += 1;
            let dl = l_pos[u as usize] - base_l;
            let df = f_pos[h as usize] - base_f;
            if dl < df {
                u += 1;
            } else if df < dl {
                h += 1;
            } else {
                cuts += 1;
                let pw = l_pos[u as usize] - l_pos[cur_l as usize];
                register_piece(
                    cur_l, u, cur_f, h, pw, word, active, l_owner, f_owner, core, metrics,
                );
                cur_l = u;
                cur_f = h;
                u += 1;
                h += 1;
            }
        }
        if cuts == 0 && emit_unsplit_to_core {
            core.push(CoreVertex {
                l_lo,
                l_hi,
                f_lo,
                f_hi,
                l_start: base_l,
                f_start: base_f,
                w,
                word,
            });
        } else {
            let pw = l_pos[l_hi as usize] - l_pos[cur_l as usize];
            register_piece(
                cur_l, l_hi, cur_f, f_hi, pw, word, active, l_owner, f_owner, core, metrics,
            );
        }
        (scans, cuts)
    };

    // Step 0: Initial F-bucket coincidence splitting.
    for bk in &col.buckets {
        let deg_l = bk.l_hi - bk.l_lo;
        let deg_f = bk.f_hi - bk.f_lo;
        if deg_l == 1 || deg_f == 1 {
            register_piece(
                bk.l_lo,
                bk.l_hi,
                bk.f_lo,
                bk.f_hi,
                bk.w,
                bk.sym as u32,
                &mut active,
                &mut l_owner,
                &mut f_owner,
                &mut core,
                &mut metrics,
            );
        } else {
            let (scans, cuts) = split_coincidences(
                bk.l_lo,
                bk.l_hi,
                bk.f_lo,
                bk.f_hi,
                bk.w,
                bk.sym as u32,
                false,
                &mut active,
                &mut l_owner,
                &mut f_owner,
                &mut core,
                &mut metrics,
            );
            metrics.initial_bucket_scans += scans;
            metrics.initial_bucket_cuts += cuts;
        }
    }

    // Step 1: Bucket original strips 0..r by width in O(r) (counting sort for w<=SMALL_W,
    // sort only the rare large strips w>SMALL_W).
    const SMALL_W: usize = 4096;
    let mut small_counts = vec![0u32; SMALL_W + 1];
    let mut large_strips: Vec<(u32, u32)> = Vec::new();
    for s in 0..r {
        let w = l_pos[s + 1] - l_pos[s];
        metrics.band_init_strips[width_band(w)] += 1;
        if (w as usize) <= SMALL_W {
            small_counts[w as usize] += 1;
        } else {
            large_strips.push((w, s as u32));
        }
    }
    large_strips.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));

    let mut small_offsets = vec![0u32; SMALL_W + 2];
    let mut small_total = 0u32;
    for w in 1..=SMALL_W {
        small_offsets[w] = small_total;
        small_total += small_counts[w];
    }
    small_offsets[SMALL_W + 1] = small_total;

    let mut small_order = vec![0u32; small_total as usize];
    let mut small_cursor = small_offsets[..=SMALL_W].to_vec();
    for s in 0..r {
        let w = (l_pos[s + 1] - l_pos[s]) as usize;
        if w <= SMALL_W {
            let pos = small_cursor[w] as usize;
            small_cursor[w] += 1;
            small_order[pos] = s as u32;
        }
    }

    // Helper closure to process one exact width level `w` given all strips of width `w`.
    let mut closed_cycle = false;
    let process_width = |w: u32,
                         strips_w: &[u32],
                         active: &mut Vec<ActiveVertex>,
                         l_owner: &mut [u32],
                         f_owner: &mut [u32],
                         core: &mut Vec<CoreVertex>,
                         book: &mut Book,
                         metrics: &mut WocMetrics,
                         closed_cycle: &mut bool| {
        if strips_w.is_empty() {
            return;
        }
        let band = width_band(w);

        // Pass A: Contract every maximal path v_0 -> v_1 -> ... -> v_m (m >= 1) of width w.
        for &s in strips_w {
            if s == p_strip {
                continue;
            }
            let u_id = f_owner[s as usize];
            let v_id = l_owner[s as usize];
            if u_id == NONE || v_id == NONE {
                continue;
            }
            let u = active[u_id as usize];
            // Is `u` preceded by an active match edge of width w?
            if u.l_hi - u.l_lo == 1 {
                let s_in = u.l_lo;
                if s_in != p_strip && f_owner[s_in as usize] != NONE {
                    // Not the head of its chain; will be walked from the true head.
                    continue;
                }
            }

            // `u` is the unique head v_0 of a maximal chain of width w!
            // Clear v_0's unmatched l_owner if any.
            if u.l_hi - u.l_lo == 1 {
                l_owner[u.l_lo as usize] = NONE;
            }
            active[u_id as usize].alive = false;

            let mut cur_id = u_id;
            let mut cur = u;
            let mut word = u.word;
            let mut chain_len: u64 = 0;

            while cur.f_hi - cur.f_lo == 1 {
                let es = f_to_l[cur.f_lo as usize];
                if es == p_strip {
                    break;
                }
                let nxt_id = l_owner[es as usize];
                if nxt_id == NONE {
                    break;
                }
                // Consume edge `es` and vertex `nxt_id`.
                f_owner[es as usize] = NONE;
                l_owner[es as usize] = NONE;
                let nxt = active[nxt_id as usize];
                active[nxt_id as usize].alive = false;
                word = book.pair(word, nxt.word, w);
                chain_len += 1;
                cur_id = nxt_id;
                cur = nxt;
            }
            let _ = cur_id;

            // Clear v_m's unmatched f_owner if any.
            if cur.f_hi - cur.f_lo == 1 {
                let es = f_to_l[cur.f_lo as usize];
                f_owner[es as usize] = NONE;
            }

            metrics.chains_contracted += 1;
            metrics.chain_max_len = metrics.chain_max_len.max(chain_len);
            metrics.smooth += chain_len;
            metrics.band_chains[band] += 1;
            metrics.band_smooth[band] += chain_len;

            // Only chains with w > 1 AND deg_L(v_0) >= 2 AND deg_F(v_m) >= 2 can have a coincidence!
            if w > 1 && (u.l_hi - u.l_lo) > 1 && (cur.f_hi - cur.f_lo) > 1 {
                metrics.chains_scanned += 1;
                let (scans, cuts) = split_coincidences(
                    u.l_lo, u.l_hi, cur.f_lo, cur.f_hi, w, word, true, active, l_owner, f_owner,
                    core, metrics,
                );
                metrics.chain_scans += scans;
                metrics.chain_cuts += cuts;
                metrics.band_chain_scans[band] += scans;
                metrics.band_chain_cuts[band] += cuts;
            } else {
                metrics.chains_skipped_scan += 1;
                core.push(CoreVertex {
                    l_lo: u.l_lo,
                    l_hi: u.l_hi,
                    f_lo: cur.f_lo,
                    f_hi: cur.f_hi,
                    l_start: l_pos[u.l_lo as usize],
                    f_start: f_pos[cur.f_lo as usize],
                    w,
                    word,
                });
            }
        }

        // Pass B: Detect non-primitive cycles and emit leftover unmatched width-w vertices to K_1.
        for &s in strips_w {
            let u_id = f_owner[s as usize];
            let v_id = l_owner[s as usize];
            if s != p_strip && u_id != NONE && v_id != NONE {
                *closed_cycle = true;
                return;
            }
            if u_id != NONE {
                let av = &mut active[u_id as usize];
                if av.alive {
                    av.alive = false;
                    let v = *av;
                    if v.l_hi - v.l_lo == 1 {
                        l_owner[v.l_lo as usize] = NONE;
                    }
                    if v.f_hi - v.f_lo == 1 {
                        f_owner[f_to_l[v.f_lo as usize] as usize] = NONE;
                    }
                    core.push(CoreVertex {
                        l_lo: v.l_lo,
                        l_hi: v.l_hi,
                        f_lo: v.f_lo,
                        f_hi: v.f_hi,
                        l_start: l_pos[v.l_lo as usize],
                        f_start: f_pos[v.f_lo as usize],
                        w,
                        word: v.word,
                    });
                } else {
                    f_owner[s as usize] = NONE;
                }
            }
            if v_id != NONE {
                let av = &mut active[v_id as usize];
                if av.alive {
                    av.alive = false;
                    let v = *av;
                    if v.l_hi - v.l_lo == 1 {
                        l_owner[v.l_lo as usize] = NONE;
                    }
                    if v.f_hi - v.f_lo == 1 {
                        f_owner[f_to_l[v.f_lo as usize] as usize] = NONE;
                    }
                    core.push(CoreVertex {
                        l_lo: v.l_lo,
                        l_hi: v.l_hi,
                        f_lo: v.f_lo,
                        f_hi: v.f_hi,
                        l_start: l_pos[v.l_lo as usize],
                        f_start: f_pos[v.f_lo as usize],
                        w,
                        word: v.word,
                    });
                } else {
                    l_owner[s as usize] = NONE;
                }
            }
        }
    };

    // Step 2a: Process large widths (> SMALL_W) in strictly decreasing order.
    let mut li = 0usize;
    let mut large_buf: Vec<u32> = Vec::new();
    while li < large_strips.len() && !closed_cycle {
        let w = large_strips[li].0;
        if w < w_min {
            break;
        }
        large_buf.clear();
        while li < large_strips.len() && large_strips[li].0 == w {
            large_buf.push(large_strips[li].1);
            li += 1;
        }
        process_width(
            w,
            &large_buf,
            &mut active,
            &mut l_owner,
            &mut f_owner,
            &mut core,
            &mut book,
            &mut metrics,
            &mut closed_cycle,
        );
    }

    // Step 2b: Process small widths (SMALL_W down to w_min) in strictly decreasing order.
    let top_small = SMALL_W;
    let bot_small = (w_min as usize).min(SMALL_W + 1);
    for w in (bot_small..=top_small).rev() {
        if closed_cycle {
            break;
        }
        let lo = small_offsets[w] as usize;
        let hi = small_offsets[w + 1] as usize;
        if lo < hi {
            process_width(
                w as u32,
                &small_order[lo..hi],
                &mut active,
                &mut l_owner,
                &mut f_owner,
                &mut core,
                &mut book,
                &mut metrics,
                &mut closed_cycle,
            );
        }
    }

    // If truncated at w_min > 1, flush all remaining live vertices (widths < w_min) into `core`.
    if w_min > 1 && !closed_cycle {
        for av in &mut active {
            if av.alive {
                av.alive = false;
                let w = l_pos[av.l_hi as usize] - l_pos[av.l_lo as usize];
                core.push(CoreVertex {
                    l_lo: av.l_lo,
                    l_hi: av.l_hi,
                    f_lo: av.f_lo,
                    f_hi: av.f_hi,
                    l_start: l_pos[av.l_lo as usize],
                    f_start: f_pos[av.f_lo as usize],
                    w,
                    word: av.word,
                });
            }
        }
    }

    // Finalize metrics.
    metrics.total_scans = metrics.initial_bucket_scans + metrics.chain_scans;
    metrics.total_cuts = metrics.initial_bucket_cuts + metrics.chain_cuts;
    metrics.peak_active_vertices = active.len() as u64;
    let working_bytes = col.memory_bytes()
        + (l_owner.len() + f_owner.len() + small_order.len()) * 4
        + (small_counts.len() + small_offsets.len() + small_cursor.len()) * 4
        + large_strips.len() * 8
        + active.len() * std::mem::size_of::<ActiveVertex>()
        + core.len() * std::mem::size_of::<CoreVertex>();
    metrics.working_bytes = working_bytes as u64;

    if !closed_cycle {
        let mut total_edges_l = 0u64;
        let mut total_mass = 0u64;
        for v in &core {
            let deg_l = (v.l_hi - v.l_lo) as u64;
            let b = width_band(v.w);
            total_edges_l += deg_l;
            total_mass += v.w as u64;
            metrics.band_core_vertices[b] += 1;
            metrics.band_core_edges_l[b] += deg_l;
            metrics.band_core_mass[b] += v.w as u64;
        }
        metrics.vertices = core.len() as u64;
        metrics.edges = total_edges_l;
        metrics.mass = total_mass;
    }

    WocResult {
        core,
        book,
        metrics,
        closed_cycle,
    }
}

/// Convert `mibz2::runs::Runs::records()` (`(byte << 8) | len`, capped at 255) into coalesced `Run`s
/// reusing `out`.
pub fn mibz2_records_to_runs(records: &[u16], out: &mut Vec<Run>) -> u32 {
    out.clear();
    let mut total = 0u32;
    let mut cur_sym: u16 = u16::MAX;
    let mut cur_len: u32 = 0;
    for &rec in records {
        let sym = rec >> 8;
        let len = (rec & 0xFF) as u32;
        total += len;
        if sym == cur_sym {
            cur_len += len;
        } else {
            if cur_sym != u16::MAX {
                out.push(Run {
                    sym: cur_sym as u8,
                    len: cur_len,
                });
            }
            cur_sym = sym;
            cur_len = len;
        }
    }
    if cur_sym != u16::MAX {
        out.push(Run {
            sym: cur_sym as u8,
            len: cur_len,
        });
    }
    total
}

/// Reusable scratch buffers for zero-allocation-per-block `WOC-1` (fair comparison against Open's `Scratch`).
#[derive(Default)]
pub struct WocScratch {
    pub runs: Vec<Run>,
    pub l_pos: Vec<u32>,
    pub l_sym: Vec<u8>,
    pub f_pos: Vec<u32>,
    pub l_to_f: Vec<u32>,
    pub f_to_l: Vec<u32>,
    pub f_widths: Vec<u32>,
    pub buckets: Vec<BucketInit>,
    pub l_owner: Vec<u32>,
    pub f_owner: Vec<u32>,
    active: Vec<ActiveVertex>,
    pub core: Vec<CoreVertex>,
    pub small_counts: Vec<u32>,
    pub small_offsets: Vec<u32>,
    pub small_cursor: Vec<u32>,
    pub small_order: Vec<u32>,
    pub large_strips: Vec<(u32, u32)>,
    pub large_buf: Vec<u32>,
    pub book_left: Vec<u32>,
    pub book_right: Vec<u32>,
    pub book_len: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WocPhaseTimes {
    pub refine_ms: f64,
    pub step0_buckets_ms: f64,
    pub step1_sort_ms: f64,
    pub step2_w2plus_ms: f64,
    pub step2_w1_ms: f64,
    pub vertices: u64,
    pub smooth: u64,
    pub cuts: u64,
}

impl WocPhaseTimes {
    pub fn add(&mut self, o: &Self) {
        self.refine_ms += o.refine_ms;
        self.step0_buckets_ms += o.step0_buckets_ms;
        self.step1_sort_ms += o.step1_sort_ms;
        self.step2_w2plus_ms += o.step2_w2plus_ms;
        self.step2_w1_ms += o.step2_w1_ms;
        self.vertices += o.vertices;
        self.smooth += o.smooth;
        self.cuts += o.cuts;
    }
}

/// Streaming zero-allocation-per-block `WOC-1` with exact internal sub-phase timing.
/// When `w_min > 1`, skips indexing and width-bucketing strips of width `< w_min` entirely!
pub fn run_woc1_scratch(
    runs: &[Run],
    n: u32,
    p: u32,
    w_min: u32,
    sc: &mut WocScratch,
    timed: bool,
) -> WocPhaseTimes {
    use std::time::Instant;
    let mut pt = WocPhaseTimes::default();

    // --- Refine runs into O(r) strips ---
    let t_ref = if timed { Some(Instant::now()) } else { None };
    let mut counts = [0u32; 256];
    for &run in runs {
        counts[run.sym as usize] += run.len;
    }
    let mut bucket_end = [0u32; 256];
    let mut bucket_sym = [0u8; 256];
    let mut num_buckets = 0usize;
    let mut acc = 0u32;
    for (c, &cnt) in counts.iter().enumerate() {
        if cnt > 0 {
            acc += cnt;
            bucket_end[num_buckets] = acc;
            bucket_sym[num_buckets] = c as u8;
            num_buckets += 1;
        }
    }

    sc.l_pos.clear();
    sc.l_sym.clear();
    let mut strip_counts = [0u32; 256];
    let mut l_bucket_hi = [0u32; 256];
    let mut i = 0u32;
    let mut h = 0usize;
    let mut p_strip = NONE;

    for &run in runs {
        let mut rem = run.len;
        while rem > 0 {
            while bucket_end[h] <= i {
                l_bucket_hi[h] = sc.l_pos.len() as u32;
                h += 1;
            }
            let mut k = rem.min(bucket_end[h] - i);
            if i == p {
                k = 1;
                p_strip = sc.l_pos.len() as u32;
            } else if i < p {
                k = k.min(p - i);
            }
            sc.l_pos.push(i);
            sc.l_sym.push(run.sym);
            strip_counts[run.sym as usize] += 1;
            i += k;
            rem -= k;
        }
    }
    while h < num_buckets {
        l_bucket_hi[h] = sc.l_pos.len() as u32;
        h += 1;
    }
    let r = sc.l_pos.len();
    sc.l_pos.push(n);

    let mut f_strip_start = [0u32; 256];
    let mut f_acc = 0u32;
    for c in 0..256 {
        f_strip_start[c] = f_acc;
        f_acc += strip_counts[c];
    }
    let mut f_cursor = f_strip_start;
    sc.l_to_f.resize(r, 0);
    sc.f_to_l.resize(r, 0);
    sc.f_widths.resize(r, 0);
    for s in 0..r {
        let c = sc.l_sym[s] as usize;
        let fj = f_cursor[c];
        f_cursor[c] += 1;
        sc.l_to_f[s] = fj;
        sc.f_to_l[fj as usize] = s as u32;
        sc.f_widths[fj as usize] = sc.l_pos[s + 1] - sc.l_pos[s];
    }
    sc.f_pos.clear();
    sc.f_pos.reserve(r + 1);
    let mut fp = 0u32;
    for s in 0..r {
        sc.f_pos.push(fp);
        fp += sc.f_widths[s];
    }
    sc.f_pos.push(n);

    sc.buckets.clear();
    let mut prev_l_hi = 0u32;
    for bi in 0..num_buckets {
        let sym = bucket_sym[bi];
        let l_lo = prev_l_hi;
        let l_hi = l_bucket_hi[bi];
        prev_l_hi = l_hi;
        let f_lo = f_strip_start[sym as usize];
        let f_hi = f_lo + strip_counts[sym as usize];
        sc.buckets.push(BucketInit {
            l_lo,
            l_hi,
            f_lo,
            f_hi,
            w: counts[sym as usize],
            sym,
        });
    }
    if let Some(t) = t_ref {
        pt.refine_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    // --- Step 0: Initial F-bucket coincidence splitting ---
    let t_s0 = if timed { Some(Instant::now()) } else { None };
    sc.book_left.clear();
    sc.book_right.clear();
    sc.book_len.clear();
    for c in 0u32..256 {
        sc.book_left.push(c);
        sc.book_right.push(NONE);
        sc.book_len.push(1);
    }
    sc.l_owner.clear();
    sc.l_owner.resize(r, NONE);
    sc.f_owner.clear();
    sc.f_owner.resize(r, NONE);
    sc.active.clear();
    sc.core.clear();

    let l_pos = &sc.l_pos;
    let f_pos = &sc.f_pos;
    let f_to_l = &sc.f_to_l;

    let register_piece = |l_lo: u32,
                          l_hi: u32,
                          f_lo: u32,
                          f_hi: u32,
                          w: u32,
                          word: u32,
                          active: &mut Vec<ActiveVertex>,
                          l_owner: &mut [u32],
                          f_owner: &mut [u32],
                          core: &mut Vec<CoreVertex>| {
        let deg_l = l_hi - l_lo;
        let deg_f = f_hi - f_lo;
        if w < w_min || (deg_l > 1 && deg_f > 1) {
            core.push(CoreVertex {
                l_lo,
                l_hi,
                f_lo,
                f_hi,
                l_start: l_pos[l_lo as usize],
                f_start: f_pos[f_lo as usize],
                w,
                word,
            });
            return;
        }
        let id = active.len() as u32;
        active.push(ActiveVertex {
            l_lo,
            l_hi,
            f_lo,
            f_hi,
            word,
            alive: true,
        });
        if deg_l == 1 {
            l_owner[l_lo as usize] = id;
        }
        if deg_f == 1 {
            let s = f_to_l[f_lo as usize];
            f_owner[s as usize] = id;
        }
    };

    let split_coincidences = |l_lo: u32,
                              l_hi: u32,
                              f_lo: u32,
                              f_hi: u32,
                              w: u32,
                              word: u32,
                              emit_unsplit_to_core: bool,
                              active: &mut Vec<ActiveVertex>,
                              l_owner: &mut [u32],
                              f_owner: &mut [u32],
                              core: &mut Vec<CoreVertex>|
     -> u64 {
        let base_l = l_pos[l_lo as usize];
        let base_f = f_pos[f_lo as usize];
        let mut u = l_lo + 1;
        let mut h = f_lo + 1;
        let mut cur_l = l_lo;
        let mut cur_f = f_lo;
        let mut cuts = 0u64;
        while u < l_hi && h < f_hi {
            let dl = l_pos[u as usize] - base_l;
            let df = f_pos[h as usize] - base_f;
            if dl < df {
                u += 1;
            } else if df < dl {
                h += 1;
            } else {
                cuts += 1;
                let pw = l_pos[u as usize] - l_pos[cur_l as usize];
                register_piece(cur_l, u, cur_f, h, pw, word, active, l_owner, f_owner, core);
                cur_l = u;
                cur_f = h;
                u += 1;
                h += 1;
            }
        }
        if cuts == 0 && emit_unsplit_to_core {
            core.push(CoreVertex {
                l_lo,
                l_hi,
                f_lo,
                f_hi,
                l_start: base_l,
                f_start: base_f,
                w,
                word,
            });
        } else {
            let pw = l_pos[l_hi as usize] - l_pos[cur_l as usize];
            register_piece(
                cur_l, l_hi, cur_f, f_hi, pw, word, active, l_owner, f_owner, core,
            );
        }
        cuts
    };

    for bi in 0..sc.buckets.len() {
        let bk = sc.buckets[bi];
        if bk.l_hi - bk.l_lo == 1 || bk.f_hi - bk.f_lo == 1 {
            register_piece(
                bk.l_lo,
                bk.l_hi,
                bk.f_lo,
                bk.f_hi,
                bk.w,
                bk.sym as u32,
                &mut sc.active,
                &mut sc.l_owner,
                &mut sc.f_owner,
                &mut sc.core,
            );
        } else {
            pt.cuts += split_coincidences(
                bk.l_lo,
                bk.l_hi,
                bk.f_lo,
                bk.f_hi,
                bk.w,
                bk.sym as u32,
                false,
                &mut sc.active,
                &mut sc.l_owner,
                &mut sc.f_owner,
                &mut sc.core,
            );
        }
    }
    if let Some(t) = t_s0 {
        pt.step0_buckets_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    // --- Step 1: Bucket strips of width >= w_min ---
    let t_s1 = if timed { Some(Instant::now()) } else { None };
    const SMALL_W: usize = 4096;
    sc.small_counts.clear();
    sc.small_counts.resize(SMALL_W + 1, 0);
    sc.large_strips.clear();
    for s in 0..r {
        let w = l_pos[s + 1] - l_pos[s];
        if w < w_min {
            continue;
        }
        if (w as usize) <= SMALL_W {
            sc.small_counts[w as usize] += 1;
        } else {
            sc.large_strips.push((w, s as u32));
        }
    }
    sc.large_strips
        .sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    sc.small_offsets.clear();
    sc.small_offsets.resize(SMALL_W + 2, 0);
    let mut small_total = 0u32;
    let bot_small = (w_min as usize).min(SMALL_W + 1);
    for w in bot_small..=SMALL_W {
        sc.small_offsets[w] = small_total;
        small_total += sc.small_counts[w];
    }
    sc.small_offsets[SMALL_W + 1] = small_total;
    sc.small_order.resize(small_total as usize, 0);
    sc.small_cursor.clear();
    sc.small_cursor
        .extend_from_slice(&sc.small_offsets[..=SMALL_W]);
    for s in 0..r {
        let w = l_pos[s + 1] - l_pos[s];
        if w >= w_min && (w as usize) <= SMALL_W {
            let wu = w as usize;
            let pos = sc.small_cursor[wu] as usize;
            sc.small_cursor[wu] += 1;
            sc.small_order[pos] = s as u32;
        }
    }
    if let Some(t) = t_s1 {
        pt.step1_sort_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    // --- Step 2: Descending widths (timed separately for w>=2 vs w==1) ---
    let process_width = |w: u32,
                         strips_w: &[u32],
                         active: &mut Vec<ActiveVertex>,
                         l_owner: &mut [u32],
                         f_owner: &mut [u32],
                         core: &mut Vec<CoreVertex>,
                         book_left: &mut Vec<u32>,
                         book_right: &mut Vec<u32>,
                         book_len: &mut Vec<u32>,
                         pt: &mut WocPhaseTimes| {
        for &s in strips_w {
            if s == p_strip {
                continue;
            }
            let u_id = f_owner[s as usize];
            let v_id = l_owner[s as usize];
            if u_id == NONE || v_id == NONE {
                continue;
            }
            let u = active[u_id as usize];
            if u.l_hi - u.l_lo == 1 {
                let s_in = u.l_lo;
                if s_in != p_strip && f_owner[s_in as usize] != NONE {
                    continue;
                }
                l_owner[s_in as usize] = NONE;
            }
            active[u_id as usize].alive = false;
            let mut cur = u;
            let mut word = u.word;
            while cur.f_hi - cur.f_lo == 1 {
                let es = f_to_l[cur.f_lo as usize];
                if es == p_strip {
                    break;
                }
                let nxt_id = l_owner[es as usize];
                if nxt_id == NONE {
                    break;
                }
                f_owner[es as usize] = NONE;
                l_owner[es as usize] = NONE;
                let nxt = active[nxt_id as usize];
                active[nxt_id as usize].alive = false;
                let nid = book_left.len() as u32;
                book_left.push(word);
                book_right.push(nxt.word);
                let nl = book_len[word as usize] + book_len[nxt.word as usize];
                book_len.push(nl);
                word = nid;
                pt.smooth += 1;
                cur = nxt;
            }
            if cur.f_hi - cur.f_lo == 1 {
                f_owner[f_to_l[cur.f_lo as usize] as usize] = NONE;
            }
            if w > 1 && (u.l_hi - u.l_lo) > 1 && (cur.f_hi - cur.f_lo) > 1 {
                pt.cuts += split_coincidences(
                    u.l_lo, u.l_hi, cur.f_lo, cur.f_hi, w, word, true, active, l_owner, f_owner,
                    core,
                );
            } else {
                core.push(CoreVertex {
                    l_lo: u.l_lo,
                    l_hi: u.l_hi,
                    f_lo: cur.f_lo,
                    f_hi: cur.f_hi,
                    l_start: l_pos[u.l_lo as usize],
                    f_start: f_pos[cur.f_lo as usize],
                    w,
                    word,
                });
            }
        }
        for &s in strips_w {
            let u_id = f_owner[s as usize];
            let v_id = l_owner[s as usize];
            if u_id != NONE {
                let av = &mut active[u_id as usize];
                if av.alive {
                    av.alive = false;
                    let v = *av;
                    if v.l_hi - v.l_lo == 1 {
                        l_owner[v.l_lo as usize] = NONE;
                    }
                    if v.f_hi - v.f_lo == 1 {
                        f_owner[f_to_l[v.f_lo as usize] as usize] = NONE;
                    }
                    core.push(CoreVertex {
                        l_lo: v.l_lo,
                        l_hi: v.l_hi,
                        f_lo: v.f_lo,
                        f_hi: v.f_hi,
                        l_start: l_pos[v.l_lo as usize],
                        f_start: f_pos[v.f_lo as usize],
                        w,
                        word: v.word,
                    });
                } else {
                    f_owner[s as usize] = NONE;
                }
            }
            if v_id != NONE {
                let av = &mut active[v_id as usize];
                if av.alive {
                    av.alive = false;
                    let v = *av;
                    if v.l_hi - v.l_lo == 1 {
                        l_owner[v.l_lo as usize] = NONE;
                    }
                    if v.f_hi - v.f_lo == 1 {
                        f_owner[f_to_l[v.f_lo as usize] as usize] = NONE;
                    }
                    core.push(CoreVertex {
                        l_lo: v.l_lo,
                        l_hi: v.l_hi,
                        f_lo: v.f_lo,
                        f_hi: v.f_hi,
                        l_start: l_pos[v.l_lo as usize],
                        f_start: f_pos[v.f_lo as usize],
                        w,
                        word: v.word,
                    });
                } else {
                    l_owner[s as usize] = NONE;
                }
            }
        }
    };

    let t_w2 = if timed { Some(Instant::now()) } else { None };
    let mut li = 0usize;
    while li < sc.large_strips.len() {
        let w = sc.large_strips[li].0;
        sc.large_buf.clear();
        while li < sc.large_strips.len() && sc.large_strips[li].0 == w {
            sc.large_buf.push(sc.large_strips[li].1);
            li += 1;
        }
        process_width(
            w,
            &sc.large_buf,
            &mut sc.active,
            &mut sc.l_owner,
            &mut sc.f_owner,
            &mut sc.core,
            &mut sc.book_left,
            &mut sc.book_right,
            &mut sc.book_len,
            &mut pt,
        );
    }
    let bot_w2 = bot_small.max(2);
    for w in (bot_w2..=SMALL_W).rev() {
        let lo = sc.small_offsets[w] as usize;
        let hi = sc.small_offsets[w + 1] as usize;
        if lo < hi {
            process_width(
                w as u32,
                &sc.small_order[lo..hi],
                &mut sc.active,
                &mut sc.l_owner,
                &mut sc.f_owner,
                &mut sc.core,
                &mut sc.book_left,
                &mut sc.book_right,
                &mut sc.book_len,
                &mut pt,
            );
        }
    }
    if let Some(t) = t_w2 {
        pt.step2_w2plus_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    if w_min == 1 {
        let t_w1 = if timed { Some(Instant::now()) } else { None };
        let lo = sc.small_offsets[1] as usize;
        let hi = sc.small_offsets[2] as usize;
        if lo < hi {
            process_width(
                1,
                &sc.small_order[lo..hi],
                &mut sc.active,
                &mut sc.l_owner,
                &mut sc.f_owner,
                &mut sc.core,
                &mut sc.book_left,
                &mut sc.book_right,
                &mut sc.book_len,
                &mut pt,
            );
        }
        if let Some(t) = t_w1 {
            pt.step2_w1_ms = t.elapsed().as_secs_f64() * 1000.0;
        }
    }

    pt.vertices = sc.core.len() as u64;
    pt
}
