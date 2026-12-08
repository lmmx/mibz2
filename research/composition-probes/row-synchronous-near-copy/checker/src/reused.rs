// Minimal pure-Rust SHA-256 (FIPS 180-4) for corpus pin verification
// ---------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    const K_FIPS: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.as_chunks::<64>().0 {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K_FIPS[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// Exact BWT & OpenCells kept-set model
// ---------------------------------------------------------------------------

struct RawBlock {
    idx: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    r_orig: usize,
    open_admitted: bool,
}

fn load_blocks(path: &str, expected_sha: &str) -> Vec<RawBlock> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let got = sha256_hex(&data);
    assert_eq!(
        got, expected_sha,
        "{path}: SHA-256 mismatch: got {got}, expected {expected_sha}"
    );
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut all = Vec::new();
    let mut raw_idx = 0usize;
    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr as usize;
        syms = b.syms;
        let idx = raw_idx;
        raw_idx += 1;
        if n < 1024 {
            continue;
        }
        let mut r_orig = 1usize;
        for i in 1..n {
            if ll[i] != ll[i - 1] {
                r_orig += 1;
            }
        }
        let open_admitted = r_orig * 64 >= n && r_orig * 100 < 21 * n;
        all.push(RawBlock {
            idx,
            orig_ptr,
            l: ll.clone(),
            counts,
            r_orig,
            open_admitted,
        });
    }
    all
}

struct BwtColumn {
    n: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    f: Vec<u8>,
    fl: Vec<u32>,
    lf: Vec<u32>,
    /// Maximal L-runs: `(start, width, byte)`
    runs: Vec<(usize, usize, u8)>,
    /// Per row: run id and run width
    row_run_id: Vec<u32>,
    row_run_width: Vec<u32>,
    /// Number of FL cycles
    num_cycles: usize,
}

impl BwtColumn {
    fn from_l(l: &[u8], orig_ptr: usize) -> Self {
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        Self::build(l, &counts, orig_ptr)
    }

    fn build(l: &[u8], counts: &[u32; 256], orig_ptr: usize) -> Self {
        let n = l.len();
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        let mut f = vec![0u8; n];
        for c in 0..256 {
            let cnt = counts[c] as usize;
            starts[c] = acc;
            f[acc..acc + cnt].fill(c as u8);
            acc += cnt;
        }
        let mut fl = vec![0u32; n];
        let mut lf = vec![0u32; n];
        let mut pos = starts;
        for (y, &b) in l.iter().enumerate() {
            let x = pos[b as usize];
            fl[x] = y as u32;
            lf[y] = x as u32;
            pos[b as usize] = x + 1;
        }

        // Maximal L-runs
        let mut runs = Vec::new();
        let mut row_run_id = vec![0u32; n];
        let mut row_run_width = vec![0u32; n];
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let rid = runs.len() as u32;
            let w = (j - i) as u32;
            runs.push((i, j - i, b));
            row_run_id[i..j].fill(rid);
            row_run_width[i..j].fill(w);
            i = j;
        }

        // Cycle decomposition along FL
        let mut cycle_id = vec![u32::MAX; n];
        let mut cycle_pos = vec![0u32; n];
        let mut cycle_len = Vec::new();
        let mut cycle_start = Vec::new();
        let mut cyc_text = Vec::with_capacity(n);
        let mut cid = 0u32;
        for r0 in 0..n {
            if cycle_id[r0] != u32::MAX {
                continue;
            }
            let cstart = cyc_text.len();
            let mut r = r0;
            let mut p = 0u32;
            loop {
                cycle_id[r] = cid;
                cycle_pos[r] = p;
                cyc_text.push(f[r]);
                r = fl[r] as usize;
                p += 1;
                if r == r0 {
                    break;
                }
            }
            cycle_start.push(cstart);
            cycle_len.push(p);
            cid += 1;
        }
        let num_cycles = cid as usize;

        Self {
            n,
            orig_ptr,
            l: l.to_vec(),
            f,
            fl,
            lf,
            runs,
            row_run_id,
            row_run_width,
            num_cycles,
        }
    }

    fn find_top_3gram_interval(&self) -> (usize, usize) {
        let n = self.n;
        let mut best = (0usize, 0usize);
        let mut best_len = 0usize;
        let mut prev: Option<[u8; 3]> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                let b0 = self.f[x];
                let y1 = self.fl[x] as usize;
                let b1 = self.f[y1];
                let y2 = self.fl[y1] as usize;
                let b2 = self.f[y2];
                Some([b0, b1, b2])
            } else {
                None
            };
            if key != prev {
                if prev.is_some() && x - run_lo > best_len {
                    best_len = x - run_lo;
                    best = (run_lo, x);
                }
                run_lo = x;
                prev = key;
            }
        }
        best
    }
}

// ---------------------------------------------------------------------------
// Induced system (S_tau, g_tau = P_tau o LF_v) exact analyzer
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct InducedSystem {
    /// Kept rows `s_0 < s_1 < ... < s_{m-1}`
    kept: Vec<u32>,
    /// Row -> rank in `kept`, or `u32::MAX` if absorbed
    row_to_kept: Vec<u32>,
    /// Number of thick strips H(tau) (counting split around orig_ptr as 2, matching src/open.rs)
    h_thick: usize,
    /// Number of thin L-runs (width <= tau)
    r_thin_runs: usize,
    /// Number of runs in the restricted column L|_S
    r_l_kept: usize,
    /// Exact open-path bundle count B_P(tau)
    b_p_bundles: usize,
    /// Dual FL induced permutation g_fl[a] = rank in S of first hit along FL after leaving s_a
    g_fl: Vec<u32>,
    /// Step length (bytes emitted) of FL excursion leaving s_a
    len_fl: Vec<u32>,
    /// Word-labelled band count of g_lf (== b_word_fl by Theorem 2B!)
    b_word_lf: usize,
    b_word_fl: usize,
    /// Unlabelled slope-+1 permutation band count of g_lf (== b_perm_fl)
    b_perm_lf: usize,
    b_perm_fl: usize,
    /// Per kept index `a in 0..m`: whether `a` starts a word-labelled band of g_fl
    fl_word_band_start: Vec<bool>,
    /// Per kept index `a in 0..m`: whether `a` starts an unlabelled slope-+1 band of g_fl
    fl_perm_band_start: Vec<bool>,
    /// Per kept index `a in 0..m`: whether `a` starts a word-labelled band of g_lf
    lf_word_band_start: Vec<bool>,
    /// Uncovered rows (cycles disjoint from S_tau)
    uncovered_rows: usize,
}

/// Computes exact induced system `(S_tau, g_tau)` in O(n) time without hashing!
/// Uses direct `L`-run and `LF`/`FL` path comparison for exact word equality between adjacent rows.
fn build_induced_system(col: &BwtColumn, tau: usize) -> InducedSystem {
    let n = col.n;
    let p = col.orig_ptr;
    let mut kept = Vec::new();
    let mut row_to_kept = vec![u32::MAX; n];
    let mut h_thick = 0usize;
    let mut r_thin_runs = 0usize;

    for &(pos, width, _) in &col.runs {
        let end = pos + width;
        if width > tau && (pos..end).contains(&p) {
            if pos < p {
                h_thick += 1;
            }
            let idx = kept.len() as u32;
            kept.push(p as u32);
            row_to_kept[p] = idx;
            if p + 1 < end {
                h_thick += 1;
            }
        } else if width <= tau {
            r_thin_runs += 1;
            for r in pos..end {
                let idx = kept.len() as u32;
                kept.push(r as u32);
                row_to_kept[r] = idx;
            }
        } else {
            h_thick += 1;
        }
    }

    let m = kept.len();
    debug_assert!(m >= 1);

    // Runs in L|_S
    let mut r_l_kept = 1usize;
    for a in 1..m {
        if col.l[kept[a] as usize] != col.l[kept[a - 1] as usize] {
            r_l_kept += 1;
        }
    }

    // Compute exact g_lf, len_lf, g_fl, len_fl in O(n) by walking each cycle that meets S_tau.
    let mut g_lf = vec![0u32; m];
    let mut len_lf = vec![0u32; m];
    let mut g_fl = vec![0u32; m];
    let mut len_fl = vec![0u32; m];
    let mut covered_rows = 0usize;

    // Also compute exact open-path map P_tau on entrances E = {LF[s] : s in S_tau}
    // Wait: we can compute P_tau's exact destination `p_dst[e]` and path length `p_len[e]`
    // while walking each excursion!
    let mut is_entrance = vec![false; n];
    let mut entrances: Vec<u32> = Vec::with_capacity(m);
    for &s in &kept {
        let e = col.lf[s as usize];
        is_entrance[e as usize] = true;
        entrances.push(e);
    }
    entrances.sort_unstable();
    let mut row_to_ent = vec![u32::MAX; n];
    for (ei, &e) in entrances.iter().enumerate() {
        row_to_ent[e as usize] = ei as u32;
    }
    let mut p_dst = vec![0u32; m];
    let mut p_len = vec![0u32; m];

    for a in 0..m {
        // Walk forward along FL from s_a until next kept row (gives g_fl[a], len_fl[a],
        // and simultaneously gives the inverse LF edge entering s_a!)
        let s_a = kept[a] as usize;
        let mut r = col.fl[s_a] as usize;
        let mut steps = 1u32;
        while row_to_kept[r] == u32::MAX {
            r = col.fl[r] as usize;
            steps += 1;
        }
        let b = row_to_kept[r] as usize;
        g_fl[a] = b as u32;
        len_fl[a] = steps;
        g_lf[b] = a as u32;
        len_lf[b] = steps;
        covered_rows += steps as usize;

        // Open path from entrance LF[s_b] goes backward along LF for (steps - 1) absorbed steps to s_a!
        let ent_row = col.lf[kept[b] as usize] as usize;
        let ei = row_to_ent[ent_row] as usize;
        p_dst[ei] = a as u32;
        p_len[ei] = steps - 1;
    }

    // Exact open-path bundle count B_P(tau):
    // Adjacent entrances e_{k-1}, e_k share an open-path bundle iff:
    //   p_dst[k] == p_dst[k-1] + 1 AND p_len[k] == p_len[k-1]
    //   AND every absorbed byte along their open LF paths matches!
    // NOTE: Because every absorbed row traversed is inside an absorbed strip, if p_len == 0
    // (both entrances are already in S_tau!), their open-path words are BOTH empty -> they merge
    // whenever p_dst[k] == p_dst[k-1] + 1!
    // When p_len > 0, check exact byte equality along their LF open paths!
    let lf_words_equal = |mut r1: usize, mut r2: usize, len: u32| -> bool {
        for _ in 0..len {
            if col.l[r1] != col.l[r2] {
                return false;
            }
            r1 = col.lf[r1] as usize;
            r2 = col.lf[r2] as usize;
        }
        true
    };
    let fl_words_equal = |mut r1: usize, mut r2: usize, len: u32| -> bool {
        for _ in 0..len {
            if col.f[r1] != col.f[r2] {
                return false;
            }
            r1 = col.fl[r1] as usize;
            r2 = col.fl[r2] as usize;
        }
        true
    };

    let mut b_p_bundles = 1usize;
    for ei in 1..m {
        let same = p_dst[ei] == p_dst[ei - 1] + 1
            && p_len[ei] == p_len[ei - 1]
            && lf_words_equal(
                entrances[ei - 1] as usize,
                entrances[ei] as usize,
                p_len[ei],
            );
        if !same {
            b_p_bundles += 1;
        }
    }

    // Exact bands of g_lf and g_fl:
    // Notice: if `g_fl[a] == g_fl[a-1] + 1` and `len_fl[a] == len_fl[a-1]`, we check `fl_words_equal`
    // (or fast LCP check `col.lcp` when `kept[a] == kept[a-1] + 1`, wait: `kept[a]` may skip an absorbed
    // thick run, so checking `fl_words_equal` directly when `g_fl[a] == g_fl[a-1] + 1 && len_fl[a] == len_fl[a-1]`
    // is 100% exact AND ultra-fast because for any two adjacent rows whose `L`-bytes / `F`-bytes match
    // at slope +1, we only check when BOTH destination AND length match!).
    let mut b_perm_lf = 1usize;
    let mut b_word_lf = 1usize;
    let mut lf_word_band_start = vec![false; m];
    lf_word_band_start[0] = true;
    for a in 1..m {
        let same_perm = g_lf[a] == g_lf[a - 1] + 1;
        if !same_perm {
            b_perm_lf += 1;
            b_word_lf += 1;
            lf_word_band_start[a] = true;
        } else {
            let same_word = len_lf[a] == len_lf[a - 1]
                && lf_words_equal(kept[a - 1] as usize, kept[a] as usize, len_lf[a]);
            if !same_word {
                b_word_lf += 1;
                lf_word_band_start[a] = true;
            }
        }
    }

    let mut b_perm_fl = 1usize;
    let mut b_word_fl = 1usize;
    let mut fl_word_band_start = vec![false; m];
    let mut fl_perm_band_start = vec![false; m];
    fl_word_band_start[0] = true;
    fl_perm_band_start[0] = true;
    for a in 1..m {
        let same_perm = g_fl[a] == g_fl[a - 1] + 1;
        if !same_perm {
            b_perm_fl += 1;
            b_word_fl += 1;
            fl_perm_band_start[a] = true;
            fl_word_band_start[a] = true;
        } else {
            let same_word = len_fl[a] == len_fl[a - 1]
                && fl_words_equal(kept[a - 1] as usize, kept[a] as usize, len_fl[a]);
            if !same_word {
                b_word_fl += 1;
                fl_word_band_start[a] = true;
            }
        }
    }

    InducedSystem {
        kept,
        row_to_kept,
        h_thick,
        r_thin_runs,
        r_l_kept,
        b_p_bundles,
        g_fl,
        len_fl,
        b_word_lf,
        b_word_fl,
        b_perm_lf,
        b_perm_fl,
        fl_word_band_start,
        fl_perm_band_start,
        lf_word_band_start,
        uncovered_rows: n - covered_rows,
    }
}

/// Verifies all proved theorems (Theorems 1, 2A, 2B) on `sys` for column `col` at threshold `tau`.
fn assert_induced_theorems(col: &BwtColumn, tau: usize, sys: &InducedSystem, label: &str) {
    // Theorem 1: exact kept-set cardinality identity
    let thin_rows: usize = col
        .runs
        .iter()
        .filter(|&&(_, w, _)| w <= tau)
        .map(|&(_, w, _)| w)
        .sum();
    let orig_in_thick = usize::from(col.row_run_width[col.orig_ptr] as usize > tau);
    assert_eq!(
        sys.kept.len(),
        thin_rows + orig_in_thick,
        "{label} tau={tau}: Theorem 1 kept size mismatch"
    );

    // Theorem 2A: exact open-path bundle bound B_P(tau) <= 3*H(tau) + 1 (when all cycles meet S_tau)
    if sys.uncovered_rows == 0 {
        let bound_bp = 3 * sys.h_thick + 1;
        assert!(
            sys.b_p_bundles <= bound_bp,
            "{label} tau={tau}: Theorem 2A B_P={} > 3*H+1={bound_bp} (H={})",
            sys.b_p_bundles,
            sys.h_thick,
        );
    }

    // Theorem 2B: exact LF/FL duality and band sandwich
    // r(L|_S) <= b_word_lf == b_word_fl <= r(L|_S) + B_P(tau) - 1
    assert_eq!(
        sys.b_word_lf, sys.b_word_fl,
        "{label} tau={tau}: Theorem 2B word-band LF/FL duality violated: {} != {}",
        sys.b_word_lf, sys.b_word_fl
    );
    assert_eq!(
        sys.b_perm_lf, sys.b_perm_fl,
        "{label} tau={tau}: Theorem 2B perm-band LF/FL duality violated: {} != {}",
        sys.b_perm_lf, sys.b_perm_fl
    );
    assert!(
        sys.b_word_lf >= sys.r_l_kept,
        "{label} tau={tau}: Theorem 2B lower bound violated: b_word={} < r(L|_S)={}",
        sys.b_word_lf,
        sys.r_l_kept
    );
    assert!(
        sys.b_word_lf < sys.r_l_kept + sys.b_p_bundles,
        "{label} tau={tau}: Theorem 2B upper bound violated: b_word={} > r(L|_S)+B_P-1={}",
        sys.b_word_lf,
        sys.r_l_kept + sys.b_p_bundles - 1
    );
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }
}

// ---------------------------------------------------------------------------
// Exact U_1 mask (top_3gram 1-use return words, matching open-selective-contraction)
// and deterministic syntactic anatomy classifier
// ---------------------------------------------------------------------------

/// Marks every decoded byte position `p in 0..n` belonging to a 1-use return word of
/// `A = I(top_3gram) U {orig_ptr}` (exact match to `open-selective-contraction`).
/// Returns `(u1_mask_by_pos, u1_bytes, text_in_order, pos_to_row)`.
fn compute_top3_u1_mask(col: &BwtColumn) -> (Vec<bool>, usize, Vec<u8>, Vec<u32>) {
    let n = col.n;
    assert_eq!(col.num_cycles, 1, "expected single-cycle real block");
    let (lo, hi) = col.find_top_3gram_interval();

    // Build decoded text in exact forward order starting at orig_ptr
    let mut text = Vec::with_capacity(n);
    let mut pos_to_row = Vec::with_capacity(n);
    let mut r = col.orig_ptr;
    for _ in 0..n {
        text.push(col.f[r]);
        pos_to_row.push(r as u32);
        r = col.fl[r] as usize;
    }

    // Mark anchor positions in decoded text order
    let mut anchor_pos = Vec::new();
    for (p, &row) in pos_to_row.iter().enumerate() {
        let ru = row as usize;
        if (ru >= lo && ru < hi) || ru == col.orig_ptr {
            anchor_pos.push(p);
        }
    }
    debug_assert_eq!(anchor_pos[0], 0);

    // Count exact frequencies of return words on text[anchor_pos[j]..anchor_pos[j+1]]
    let mut counts: HashMap<&[u8], usize> = HashMap::with_capacity(anchor_pos.len());
    let na = anchor_pos.len();
    for j in 0..na {
        let s = anchor_pos[j];
        let e = if j + 1 < na { anchor_pos[j + 1] } else { n };
        *counts.entry(&text[s..e]).or_insert(0) += 1;
    }

    let mut u1_mask = vec![false; n];
    let mut u1_bytes = 0usize;
    for j in 0..na {
        let s = anchor_pos[j];
        let e = if j + 1 < na { anchor_pos[j + 1] } else { n };
        if counts[&text[s..e]] == 1 {
            u1_mask[s..e].fill(true);
            u1_bytes += e - s;
        }
    }

    (u1_mask, u1_bytes, text, pos_to_row)
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SynClass {
    GuidHex = 0,
    EntityId = 1,
    NumericTime = 2,
    NonAsciiUtf8 = 3,
    AsciiText = 4,
    JsonPunct = 5,
}

const SYN_NAMES: [&str; 6] = [
    "guid_hex",
    "entity_id",
    "numeric_time",
    "non_ascii_utf8",
    "ascii_text",
    "json_punct",
];

fn is_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn is_uuid36(s: &[u8]) -> bool {
    if s.len() < 36 {
        return false;
    }
    for (i, &b) in s[..36].iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !is_hex(b) {
            return false;
        }
    }
    true
}

/// Deterministic, mutually exclusive syntactic byte classification of a decoded JSON/Wikidata block.
fn classify_syntax(text: &[u8]) -> Vec<u8> {
    let n = text.len();
    let mut cls = vec![SynClass::AsciiText as u8; n];

    // Pass 1: JSON punctuation & non-ASCII UTF-8 defaults
    for i in 0..n {
        let b = text[i];
        if b >= 0x80 {
            cls[i] = SynClass::NonAsciiUtf8 as u8;
        } else if matches!(
            b,
            b'"' | b':' | b',' | b'{' | b'}' | b'[' | b']' | b' ' | b'\n' | b'\r' | b'\t'
        ) {
            cls[i] = SynClass::JsonPunct as u8;
        }
    }

    // Pass 2: `\uXXXX` JSON unicode escapes -> NonAsciiUtf8
    let mut i = 0usize;
    while i + 6 <= n {
        if text[i] == b'\\'
            && text[i + 1] == b'u'
            && is_hex(text[i + 2])
            && is_hex(text[i + 3])
            && is_hex(text[i + 4])
            && is_hex(text[i + 5])
        {
            cls[i..i + 6].fill(SynClass::NonAsciiUtf8 as u8);
            i += 6;
            continue;
        }
        i += 1;
    }

    // Pass 3: UUID/GUID spans (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` and preceding `Q\d+$` prefix)
    i = 0;
    while i + 36 <= n {
        if is_uuid36(&text[i..]) {
            let mut start = i;
            // Include optional Wikidata statement GUID prefix `Q12345$` / `P123$`
            if start >= 3 && text[start - 1] == b'$' {
                let mut k = start - 1;
                while k > 0 && text[k - 1].is_ascii_digit() {
                    k -= 1;
                }
                if k > 0 && matches!(text[k - 1], b'Q' | b'P' | b'L' | b'q' | b'p' | b'l') {
                    start = k - 1;
                }
            }
            cls[start..i + 36].fill(SynClass::GuidHex as u8);
            i += 36;
            continue;
        }
        i += 1;
    }

    // Pass 4: Standalone Wikidata entity/property IDs (`Q\d+`, `P\d+`, `L\d+` bounded by delimiters)
    i = 0;
    while i < n {
        if cls[i] != SynClass::GuidHex as u8 && matches!(text[i], b'Q' | b'P' | b'L') {
            let prev_ok =
                i == 0 || matches!(text[i - 1], b'"' | b'/' | b'-' | b',' | b':' | b'[' | b' ');
            if prev_ok && i + 1 < n && text[i + 1].is_ascii_digit() {
                let mut j = i + 1;
                while j < n && text[j].is_ascii_digit() {
                    j += 1;
                }
                let next_ok = j == n
                    || matches!(
                        text[j],
                        b'"' | b'-' | b',' | b'}' | b']' | b':' | b' ' | b'/'
                    );
                if next_ok {
                    let mut all_unclaimed = true;
                    for &c in &cls[i..j] {
                        if c == SynClass::GuidHex as u8 {
                            all_unclaimed = false;
                            break;
                        }
                    }
                    if all_unclaimed {
                        cls[i..j].fill(SynClass::EntityId as u8);
                        i = j;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    // Pass 5: Numeric / coordinate / ISO-8601 timestamp tokens (digits + `+-.TZ:` inside numeric spans)
    i = 0;
    while i < n {
        if cls[i] == SynClass::AsciiText as u8
            && (text[i].is_ascii_digit() || matches!(text[i], b'+' | b'-'))
        {
            // Check if this starts a numeric/timestamp token bounded by JSON delimiters
            let prev_ok = i == 0 || matches!(text[i - 1], b'"' | b':' | b',' | b'[' | b' ');
            if prev_ok {
                let mut j = i;
                let mut digits = 0usize;
                while j < n
                    && (text[j].is_ascii_digit()
                        || matches!(
                            text[j],
                            b'+' | b'-' | b'.' | b':' | b'T' | b'Z' | b'e' | b'E'
                        ))
                {
                    if text[j].is_ascii_digit() {
                        digits += 1;
                    }
                    j += 1;
                }
                let next_ok = j == n || matches!(text[j], b'"' | b',' | b'}' | b']' | b' ' | b'\n');
                if digits >= 1 && next_ok {
                    for slot in &mut cls[i..j] {
                        if *slot == SynClass::AsciiText as u8 || *slot == SynClass::JsonPunct as u8
                        {
                            *slot = SynClass::NumericTime as u8;
                        }
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }

    cls
}