//! Exact weighted list ranking on one cycle: chasing against a one-pass splice contraction.
//! Copied from sort-gather-vs-chase-prescreen@86870dd6; `splice1` and its test arms are new.
//!
//! Contract (registration.md §2): given `succ` forming one cycle on `[0, m)`, weights `len[v] >= 1`
//! and a head `h`, produce `off` with `off[h] = 0` and `off[succ[v]] = off[v] + len[v]` along the
//! cycle read from `h`. Every method returns the identical array.
#![forbid(unsafe_code)]

pub const NIL: u32 = u32::MAX;

/// Deterministic 64-bit mixer (splitmix64 finaliser).
#[inline(always)]
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        mix(self.0)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        // Lemire's multiply-shift; the tiny bias is irrelevant to a timing instance.
        ((self.next() as u128 * n as u128) >> 64) as u64
    }
}

/// A uniform random single cycle (Sattolo) with weights uniform in 1..=15.
pub fn instance(m: usize, seed: u64) -> (Vec<u32>, Vec<u32>, u32) {
    let mut rng = Rng::new(seed);
    let mut order: Vec<u32> = (0..m as u32).collect();
    for i in (1..m).rev() {
        let j = rng.below(i as u64) as usize; // j < i: Sattolo, one cycle
        order.swap(i, j);
    }
    let mut succ = vec![0u32; m];
    for i in 0..m {
        succ[order[i] as usize] = order[(i + 1) % m];
    }
    let len: Vec<u32> = (0..m).map(|_| 1 + rng.below(15) as u32).collect();
    let h = rng.below(m as u64) as u32;
    (succ, len, h)
}

/// Is `succ` a single cycle covering `[0, m)`?
pub fn is_one_cycle(succ: &[u32]) -> bool {
    let m = succ.len();
    if m == 0 {
        return false;
    }
    let mut seen = vec![false; m];
    let mut v = 0usize;
    for _ in 0..m {
        if seen[v] {
            return false;
        }
        seen[v] = true;
        v = succ[v] as usize;
    }
    v == 0
}

/// chase-1: the serial walk.
pub fn chase1(succ: &[u32], len: &[u32], h: u32, off: &mut [u32]) {
    let m = succ.len();
    let mut v = h as usize;
    let mut acc = 0u32;
    for _ in 0..m {
        off[v] = acc;
        acc = acc.wrapping_add(len[v]);
        v = succ[v] as usize;
    }
}

/// Records for the chase: `[succ, len | ruler flag]`, one 8-byte record per row, the rulers marked
/// in the high bit of `len` (outside the clock, as Open's sampled anchors are marked at construction).
pub struct ChaseInput {
    pub rec: Vec<[u32; 2]>,
    pub rulers: Vec<u32>,
}

pub const RULER: u32 = 1 << 31;

/// The head plus K-1 rows at evenly spaced indices (deduplicated), head first.
pub fn chase_input(succ: &[u32], len: &[u32], h: u32, k: usize) -> ChaseInput {
    let m = succ.len();
    let mut rulers = vec![h];
    for i in 1..k {
        let r = ((i as u64 * m as u64) / k as u64) as u32;
        if r != h && !rulers.contains(&r) {
            rulers.push(r);
        }
    }
    let mut rec: Vec<[u32; 2]> = (0..m).map(|v| [succ[v], len[v]]).collect();
    for &r in &rulers {
        rec[r as usize][1] |= RULER;
    }
    ChaseInput { rec, rulers }
}

/// Scratch for chase-K, allocated and touched outside the clock.
pub struct ChaseScratch {
    pub seg: Vec<u16>,
    pub seg_of: Vec<u16>, // ruler row -> segment id (indexed by row; only rulers meaningful)
    pub seg_len: Vec<u32>,
    pub next_seg: Vec<u16>,
    pub base: Vec<u32>,
}

impl ChaseScratch {
    pub fn new(m: usize, k: usize) -> Self {
        ChaseScratch {
            seg: vec![0; m],
            seg_of: vec![0; m],
            seg_len: vec![0; k],
            next_seg: vec![0; k],
            base: vec![0; k],
        }
    }
}

/// chase-K (sparse ruling set). Phase 1 walks the segments interleaved, one step per live lane per
/// round, writing segment-local offsets. With `full`, phase 2 chains the rulers and phase 3 adds
/// each segment's base in one sequential pass.
pub fn chase_k(inp: &ChaseInput, s: &mut ChaseScratch, off: &mut [u32], full: bool) {
    let rec = &inp.rec;
    let k = inp.rulers.len();
    for (j, &r) in inp.rulers.iter().enumerate() {
        s.seg_of[r as usize] = j as u16;
    }
    // Live lanes: (current row, accumulated offset, segment id).
    let mut cur: Vec<u32> = inp.rulers.clone();
    let mut acc: Vec<u32> = vec![0; k];
    let mut id: Vec<u16> = (0..k as u16).collect();
    let mut live = k;
    // First step from each ruler is unconditional (the ruler itself belongs to its segment).
    let mut first = true;
    while live > 0 {
        let mut j = 0;
        while j < live {
            let v = cur[j] as usize;
            let [nx, lw] = rec[v];
            let is_ruler = lw & RULER != 0;
            if is_ruler && !first {
                // Lane j reached the next ruler: close its segment.
                let sid = id[j] as usize;
                s.seg_len[sid] = acc[j];
                s.next_seg[sid] = s.seg_of[v];
                live -= 1;
                cur[j] = cur[live];
                acc[j] = acc[live];
                id[j] = id[live];
                continue;
            }
            off[v] = acc[j];
            s.seg[v] = id[j];
            acc[j] = acc[j].wrapping_add(lw & !RULER);
            cur[j] = nx;
            j += 1;
        }
        first = false;
    }
    if !full {
        return;
    }
    // Phase 2: chain the rulers from the head's segment (id 0).
    let mut sid = 0usize;
    let mut b = 0u32;
    for _ in 0..k {
        s.base[sid] = b;
        b = b.wrapping_add(s.seg_len[sid]);
        sid = s.next_seg[sid] as usize;
    }
    // Phase 3: one sequential pass.
    for (o, &g) in off.iter_mut().zip(s.seg.iter()) {
        *o = o.wrapping_add(s.base[g as usize]);
    }
}

/// Wyllie pointer jumping on predecessor pointers: ceil(log2 m) passes of independent gathers.
pub fn wyllie(succ: &[u32], len: &[u32], h: u32, off: &mut [u32], pred: &mut Vec<u32>, val: &mut Vec<u32>,
              pred2: &mut Vec<u32>, val2: &mut Vec<u32>) {
    let m = succ.len();
    // pred and the initial values (the predecessor's weight), by independent scatters.
    for v in 0..m {
        let s = succ[v] as usize;
        pred[s] = v as u32;
        val[s] = len[v];
    }
    pred[h as usize] = NIL;
    val[h as usize] = 0;
    let mut span = 1usize;
    while span < m {
        for v in 0..m {
            let p = pred[v];
            if p == NIL {
                pred2[v] = NIL;
                val2[v] = val[v];
            } else {
                let p = p as usize;
                pred2[v] = pred[p];
                val2[v] = val[v].wrapping_add(val[p]);
            }
        }
        std::mem::swap(pred, pred2);
        std::mem::swap(val, val2);
        span <<= 1;
    }
    off.copy_from_slice(val);
}

/// Scratch for independent-set removal, allocated outside the clock.
pub struct IsrScratch {
    pub succ: Vec<u32>,
    pub pred: Vec<u32>,
    pub w: Vec<u32>,
    pub alive: Vec<u32>,
    pub alive2: Vec<u32>,
    pub gone: Vec<bool>,
    pub removed: Vec<u32>,
    pub recs: Vec<[u32; 3]>,
    pub bounds: Vec<usize>,
}

impl IsrScratch {
    pub fn new(m: usize) -> Self {
        IsrScratch {
            succ: vec![0; m],
            pred: vec![0; m],
            w: vec![0; m],
            alive: Vec::with_capacity(m),
            alive2: Vec::with_capacity(m),
            gone: vec![false; m],
            removed: Vec::with_capacity(m),
            recs: Vec::with_capacity(m),
            bounds: Vec::with_capacity(64),
        }
    }
}

#[inline(always)]
fn coin(v: u32, round: u32, seed: u64) -> bool {
    mix(seed ^ ((round as u64) << 32) ^ v as u64) & 1 == 1
}

/// Randomised independent-set removal (RAM form of Anderson-Miller / Chiang et al.).
pub fn isr(succ: &[u32], len: &[u32], h: u32, off: &mut [u32], s: &mut IsrScratch, seed: u64, base_case: usize) {
    let m = succ.len();
    s.succ.copy_from_slice(succ);
    s.w.copy_from_slice(len);
    for v in 0..m {
        s.pred[succ[v] as usize] = v as u32;
        s.gone[v] = false;
    }
    s.alive.clear();
    s.alive.extend(0..m as u32);
    s.recs.clear();
    s.bounds.clear();
    let mut round = 0u32;
    while s.alive.len() > base_case {
        s.bounds.push(s.recs.len());
        s.removed.clear();
        // Decide on the unmodified list.
        for &v in &s.alive {
            if v != h && coin(v, round, seed) && !coin(s.pred[v as usize], round, seed) {
                s.removed.push(v);
            }
        }
        // Splice (the removed set is independent: no two adjacent).
        for &v in &s.removed {
            let vu = v as usize;
            let p = s.pred[vu];
            let nx = s.succ[vu];
            let pu = p as usize;
            s.recs.push([v, p, s.w[pu]]);
            s.w[pu] = s.w[pu].wrapping_add(s.w[vu]);
            s.succ[pu] = nx;
            s.pred[nx as usize] = p;
            s.gone[vu] = true;
        }
        // Compact.
        s.alive2.clear();
        for &v in &s.alive {
            if !s.gone[v as usize] {
                s.alive2.push(v);
            }
        }
        std::mem::swap(&mut s.alive, &mut s.alive2);
        round += 1;
    }
    // Base case: serial walk of the survivors from the head.
    let mut v = h as usize;
    let mut acc = 0u32;
    for _ in 0..s.alive.len() {
        off[v] = acc;
        acc = acc.wrapping_add(s.w[v]);
        v = s.succ[v] as usize;
    }
    // Reinsert in reverse round order.
    s.bounds.push(s.recs.len());
    for r in (0..s.bounds.len() - 1).rev() {
        for &[v, p, wp] in &s.recs[s.bounds[r]..s.bounds[r + 1]] {
            off[v as usize] = off[p as usize].wrapping_add(wp);
        }
    }
}

/// sort-floor: one LSD radix sort of `(succ[v] << 32) | v` by its key, 11-bit digits. Returns the
/// number of digit passes. Not a list-ranking method: a floor for the sort-based family.
pub fn sort_floor(succ: &[u32], a: &mut Vec<u64>, b: &mut Vec<u64>) -> usize {
    const BITS: u32 = 11;
    const R: usize = 1 << BITS;
    let m = succ.len();
    let key_bits = if m <= 1 { 1 } else { 32 - ((m - 1) as u32).leading_zeros() };
    let passes = key_bits.div_ceil(BITS) as usize;
    for (v, x) in a.iter_mut().enumerate() {
        *x = ((succ[v] as u64) << 32) | v as u64;
    }
    let mut hist = vec![[0usize; R]; passes];
    for &x in a.iter() {
        let k = (x >> 32) as u32;
        for (p, hp) in hist.iter_mut().enumerate() {
            hp[((k >> (p as u32 * BITS)) as usize) & (R - 1)] += 1;
        }
    }
    for (p, hp) in hist.iter_mut().enumerate() {
        let mut sum = 0usize;
        for c in hp.iter_mut() {
            let t = *c;
            *c = sum;
            sum += t;
        }
        for &x in a.iter() {
            let d = (((x >> 32) as u32 >> (p as u32 * BITS)) as usize) & (R - 1);
            b[hp[d]] = x;
            hp[d] += 1;
        }
        std::mem::swap(a, b);
    }
    passes
}

/// Scratch for `splice1`: 16-byte nodes `[nx, pv, w, pad]` and per-row removal records.
pub struct SpliceScratch {
    pub node: Vec<[u32; 4]>,
    pub rec: Vec<[u32; 2]>, // [par, lp]
    pub pv: Vec<u32>,       // supplied predecessors for splice1-pred (built outside the clock)
}

impl SpliceScratch {
    pub fn new(m: usize) -> Self {
        SpliceScratch { node: vec![[0; 4]; m], rec: vec![[0; 2]; m], pv: vec![0; m] }
    }
}

/// Predecessors of a permutation (one scatter).
pub fn preds(succ: &[u32], pv: &mut [u32]) {
    for (v, &s) in succ.iter().enumerate() {
        pv[s as usize] = v as u32;
    }
}

/// splice1: remove every non-head row in one index-order pass of doubly linked splices, recording
/// each row's predecessor at removal and that predecessor's accumulated length; then one reverse
/// index pass places every row. With `pv_given`, predecessors come from `s.pv` (built outside).
pub fn splice1(succ: &[u32], len: &[u32], h: u32, off: &mut [u32], s: &mut SpliceScratch, pv_given: bool) {
    let m = succ.len();
    let node = &mut s.node;
    if pv_given {
        for v in 0..m {
            node[v] = [succ[v], s.pv[v], len[v], 0];
        }
    } else {
        for v in 0..m {
            node[v][0] = succ[v];
            node[v][2] = len[v];
        }
        for v in 0..m {
            node[succ[v] as usize][1] = v as u32;
        }
    }
    let hu = h as usize;
    let rec = &mut s.rec;
    for d in 0..m {
        if d == hu {
            continue;
        }
        let [n, p, w, _] = node[d];
        let (pu, nu) = (p as usize, n as usize);
        let wp = node[pu][2];
        rec[d] = [p, wp];
        node[pu][2] = wp.wrapping_add(w);
        node[pu][0] = n;
        node[nu][1] = p;
    }
    off[hu] = 0;
    for d in (0..m).rev() {
        if d == hu {
            continue;
        }
        let [p, lp] = rec[d];
        off[d] = off[p as usize].wrapping_add(lp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(succ: &[u32], len: &[u32], h: u32) -> Vec<u32> {
        let mut off = vec![0; succ.len()];
        chase1(succ, len, h, &mut off);
        off
    }

    fn all_methods_agree(succ: &[u32], len: &[u32], h: u32) {
        let m = succ.len();
        let want = reference(succ, len, h);
        assert_eq!(want[h as usize], 0);
        for k in [1usize, 2, 4, 16, 64, 256] {
            let inp = chase_input(succ, len, h, k);
            let mut s = ChaseScratch::new(m, inp.rulers.len());
            let mut off = vec![0; m];
            chase_k(&inp, &mut s, &mut off, true);
            assert_eq!(off, want, "chase-{k} m={m}");
        }
        let (mut p, mut v, mut p2, mut v2) = (vec![0; m], vec![0; m], vec![0; m], vec![0; m]);
        let mut off = vec![0; m];
        wyllie(succ, len, h, &mut off, &mut p, &mut v, &mut p2, &mut v2);
        assert_eq!(off, want, "wyllie m={m}");
        for bc in [1usize, 2, 16, 256] {
            let mut s = IsrScratch::new(m);
            let mut off = vec![0; m];
            isr(succ, len, h, &mut off, &mut s, 7, bc);
            assert_eq!(off, want, "isr base={bc} m={m}");
        }
        for given in [false, true] {
            let mut s = SpliceScratch::new(m);
            preds(succ, &mut s.pv);
            let mut off = vec![7; m];
            splice1(succ, len, h, &mut off, &mut s, given);
            assert_eq!(off, want, "splice1 given={given} m={m}");
        }
        let (mut a, mut b) = (vec![0u64; m], vec![0u64; m]);
        sort_floor(succ, &mut a, &mut b);
        for (i, &x) in a.iter().enumerate() {
            assert_eq!((x >> 32) as usize, i);
            assert_eq!(succ[(x & 0xffff_ffff) as usize] as usize, i);
        }
    }

    #[test]
    fn exhaustive_small_cycles() {
        // Every single cycle on m <= 7 (as every permutation filtered to one cycle), every head,
        // weights 1..=3 varying with the row.
        for m in 1..=7usize {
            let mut perm: Vec<u32> = (0..m as u32).collect();
            let mut count = 0;
            permute(&mut perm, 0, &mut |p| {
                if is_one_cycle(p) {
                    count += 1;
                    let len: Vec<u32> = (0..m as u32).map(|v| 1 + (v * 7 + 3) % 3).collect();
                    for h in 0..m as u32 {
                        all_methods_agree(p, &len, h);
                    }
                }
            });
            let fact: usize = (1..m).product::<usize>().max(1);
            assert_eq!(count, fact, "(m-1)! single cycles on m={m}");
        }
    }

    fn permute(a: &mut Vec<u32>, i: usize, f: &mut impl FnMut(&[u32])) {
        if i == a.len() {
            f(a);
            return;
        }
        for j in i..a.len() {
            a.swap(i, j);
            permute(a, i + 1, f);
            a.swap(i, j);
        }
    }

    #[test]
    fn random_instances() {
        for (m, seed) in [(8usize, 1u64), (100, 2), (1000, 3), (4097, 4), (65_536, 5), (116_600, 6)] {
            let (succ, len, h) = instance(m, seed);
            assert!(is_one_cycle(&succ));
            all_methods_agree(&succ, &len, h);
        }
    }
}
