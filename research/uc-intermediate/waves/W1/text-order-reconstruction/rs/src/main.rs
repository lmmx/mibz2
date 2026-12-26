//! tor-census: build-free E0 counts for the text-order-reconstruction angle (uc-intermediate W1).
//!
//! ANALYSIS ORACLE: reads the captures' T, sa and lcp. Nothing here is a decoder; every quantity
//! is a count over the captures.
//!
//! Per block it computes:
//!   * the greedy LZ77 factorisation (longest previous factor, literal when LPF = 0), with the
//!     nearest-in-rank earlier source (PSV / NSV in rotation order; larger match, tie -> nearer row);
//!   * along every copy (s, t, l): the resume-offset recurrence d_k = isa[t+k] - isa[s+k],
//!     verified at every step (sign kept, |d_{k+1}| = |d_k| + N_k, N_k counted directly on L when
//!     the window is <= 1024 rows, and by binary search in the byte's psi bucket at every step);
//!   * per step, whether the target's next row leaves the source's next row's 64 B line under four
//!     geometries (aligned 64-row L line; aligned 16-run line of a 4 B/run table; radius 64 rows;
//!     radius 16 runs), and whether N_k > 0 (a "break": the strands leave a common L run);
//!   * the same along a visit-aligned parse in Open's frame (visits = retained rows, LIMIT 16 + p):
//!     at visit i (position o) the copy covers the visits whose words lie inside [o, o + LPF[o]),
//!     resumes at visit j; and the constant-offset (break-free) prefix of that copy.
//!
//! Usage: tor-census DATA_DIR SSET ID... (prints one JSON object per block)
use std::fs;

fn rd_u32(path: &str) -> Vec<u32> {
    let b = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

const NCL: usize = 9; // length classes
const NG: usize = 6; // line geometries
fn lcls(l: usize) -> usize {
    match l {
        0..=1 => 0,
        2..=3 => 1,
        4..=7 => 2,
        8..=15 => 3,
        16..=31 => 4,
        32..=63 => 5,
        64..=127 => 6,
        128..=255 => 7,
        _ => 8,
    }
}

#[derive(Default, Clone)]
struct Agg {
    copies: u64,
    bytes: u64,
    steps: u64,
    breaks: u64,
    ool: [u64; NG],
    tail: [u64; NG], // steps from the first out-of-line step to the end (walk-the-tail strategy)
    first_break_from_end: u64, // sum over copies of (steps - first break step), 0 if no break
    nobreak: u64,
    d0_le15: u64,
    d0_1: u64,
}

fn j(v: &[u64]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

impl Agg {
    fn js(&self) -> String {
        format!(
            "{{\"copies\":{},\"bytes\":{},\"steps\":{},\"breaks\":{},\"ool\":[{}],\"tail\":[{}],\"fbfe\":{},\"nobreak\":{},\"d0_le15\":{},\"d0_1\":{}}}",
            self.copies, self.bytes, self.steps, self.breaks, j(&self.ool), j(&self.tail), self.first_break_from_end, self.nobreak,
            self.d0_le15, self.d0_1
        )
    }
}

struct Blk {
    n: usize,
    l: Vec<u8>,
    t: Vec<u8>,
    isa: Vec<u32>,
    run: Vec<u32>,
    cnt0: Vec<usize>, // C array (bucket starts), 257 entries
    psi: Vec<u32>,
}

/// One recurrence step k -> k+1 for strands s+k (source) and t+k (target). Returns
/// (N, ool flags [4], a1, b1). Panics on any violation (exactness check of the recurrence).
#[inline]
fn step(b: &Blk, s: usize, t: usize, k: usize, verify: &mut (u64, u64, u64)) -> (u64, [bool; NG], usize, usize) {
    let n = b.n;
    let a0 = b.isa[s + k] as i64;
    let b0 = b.isa[t + k] as i64;
    let a1 = b.isa[(s + k + 1) % n] as usize;
    let b1 = b.isa[(t + k + 1) % n] as usize;
    let c = b.t[t + k];
    assert_eq!(b.t[s + k], c);
    assert_eq!(b.l[a1], c);
    assert_eq!(b.l[b1], c);
    let d0 = b0 - a0;
    let d1 = b1 as i64 - a1 as i64;
    assert!(d0 != 0 && d1 != 0 && (d0 > 0) == (d1 > 0), "sign kept");
    assert!(d1.abs() >= d0.abs(), "monotone");
    let nk = (d1.abs() - d0.abs()) as u64;
    // independent check 1: c-rank by binary search in byte c's psi bucket (rows with L = c, increasing)
    let bucket = &b.psi[b.cnt0[c as usize]..b.cnt0[c as usize + 1]];
    let ra = bucket.partition_point(|&x| (x as usize) < a1);
    let rb = bucket.partition_point(|&x| (x as usize) < b1);
    let between_c = (rb as i64 - ra as i64).abs() - 1;
    let between_all = d1.abs() - 1;
    assert_eq!((between_all - between_c) as u64, nk, "recurrence via psi bucket");
    verify.0 += 1;
    // independent check 2: direct count of non-c L bytes strictly between, small windows
    let (lo, hi) = if a1 < b1 { (a1, b1) } else { (b1, a1) };
    if hi - lo <= 1024 {
        let direct = b.l[lo + 1..hi].iter().filter(|&&x| x != c).count() as u64;
        assert_eq!(direct, nk, "recurrence direct");
        verify.1 += 1;
    } else {
        verify.2 += 1;
    }
    let ool = geo(b, a1, b1);
    (nk, ool, a1, b1)
}

/// out-of-line tests for the step's next rows: aligned 64-row L line; aligned 16-run line (4 B/run);
/// radius 64 rows; radius 16 runs; radius 32 runs (2 B/run, the densest run table); aligned 32-run line
#[inline]
fn geo(b: &Blk, a1: usize, b1: usize) -> [bool; NG] {
    let dr = (b.run[a1] as i64 - b.run[b1] as i64).abs();
    [
        (a1 >> 6) != (b1 >> 6),
        (b.run[a1] >> 4) != (b.run[b1] >> 4),
        (b1 as i64 - a1 as i64).abs() >= 64,
        dr >= 16,
        dr >= 32,
        (b.run[a1] >> 5) != (b.run[b1] >> 5),
    ]
}

struct CopyRes {
    steps: u64,
    breaks: u64,
    first_break: Option<u64>,
    ool: [u64; NG],
    first_ool: [Option<u64>; NG],
}

fn run_copy(b: &Blk, s: usize, t: usize, len: usize, verify: &mut (u64, u64, u64)) -> CopyRes {
    let mut r = CopyRes { steps: 0, breaks: 0, first_break: None, ool: [0; NG], first_ool: [None; NG] };
    for k in 0..len {
        if t + k + 1 >= b.n {
            break; // the resume is the block end
        }
        let (nk, ool, _, _) = step(b, s, t, k, verify);
        r.steps += 1;
        if nk > 0 {
            r.breaks += 1;
            if r.first_break.is_none() {
                r.first_break = Some(k as u64);
            }
        }
        for g in 0..NG {
            if ool[g] {
                r.ool[g] += 1;
                if r.first_ool[g].is_none() {
                    r.first_ool[g] = Some(k as u64);
                }
            }
        }
    }
    r
}

fn add(a: &mut Agg, r: &CopyRes, len: usize, d0: i64) {
    a.copies += 1;
    a.bytes += len as u64;
    a.steps += r.steps;
    a.breaks += r.breaks;
    for g in 0..NG {
        a.ool[g] += r.ool[g];
        if let Some(f) = r.first_ool[g] {
            a.tail[g] += r.steps - f;
        }
    }
    match r.first_break {
        Some(f) => a.first_break_from_end += r.steps - f,
        None => a.nobreak += 1,
    }
    if d0.abs() <= 15 {
        a.d0_le15 += 1;
    }
    if d0.abs() == 1 {
        a.d0_1 += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = &args[1];
    let sset = &args[2];
    let man = fs::read_to_string(format!("{dir}/{sset}/manifest.tsv")).unwrap();
    let mut prim = std::collections::HashMap::new();
    for line in man.lines().skip(1) {
        let f: Vec<u64> = line.split('\t').map(|x| x.parse().unwrap()).collect();
        prim.insert(f[0] as usize, (f[2] as usize, f[3] as usize));
    }
    for a in &args[3..] {
        let id: usize = a.parse().unwrap();
        let (n, p) = prim[&id];
        let stem = format!("{dir}/{sset}/b{id:04}");
        let l = fs::read(format!("{stem}.L")).unwrap();
        let t = fs::read(format!("{stem}.T")).unwrap();
        let sa = rd_u32(&format!("{stem}.sa"));
        let lcp = rd_u32(&format!("{stem}.lcp"));
        assert_eq!(l.len(), n);
        let mut isa = vec![0u32; n];
        for (row, &pos) in sa.iter().enumerate() {
            isa[pos as usize] = row as u32;
        }
        assert_eq!(isa[0] as usize, p);
        // runs, retained rows, C array, psi
        let mut run = vec![0u32; n];
        let mut rlen: Vec<u32> = Vec::new();
        let mut rid = 0u32;
        for i in 0..n {
            if i > 0 && l[i] != l[i - 1] {
                rid += 1;
            }
            run[i] = rid;
        }
        rlen.resize(rid as usize + 1, 0);
        for i in 0..n {
            rlen[run[i] as usize] += 1;
        }
        let r_runs = rlen.len();
        let retained: Vec<bool> = (0..n).map(|i| rlen[run[i] as usize] <= 16 || i == p).collect();
        let m = retained.iter().filter(|&&x| x).count();
        let mut cnt0 = vec![0usize; 257];
        for &c in &l {
            cnt0[c as usize + 1] += 1;
        }
        for c in 0..256 {
            cnt0[c + 1] += cnt0[c];
        }
        let mut psi = vec![0u32; n];
        let mut nx = cnt0.clone();
        for (i, &c) in l.iter().enumerate() {
            psi[nx[c as usize]] = i as u32;
            nx[c as usize] += 1;
        }
        // LPF with nearest-in-rank sources (PSV / NSV in rotation order)
        let mut best = vec![0u32; n];
        let mut src = vec![u32::MAX; n];
        let mut lpsv = vec![0u32; n]; // PSV side (nearest earlier row above) match and source
        let mut spsv = vec![u32::MAX; n];
        let mut lnsv = vec![0u32; n]; // NSV side (nearest earlier row below)
        let mut snsv = vec![u32::MAX; n];
        {
            let mut st: Vec<(u32, u32)> = Vec::new(); // (pos, run-min lcp to the next entry)
            for k in 0..n {
                let pos = sa[k];
                let mut runm = if k > 0 { lcp[k] } else { 0 };
                while let Some(&(q, rm)) = st.last() {
                    if q > pos {
                        runm = runm.min(rm);
                        st.pop();
                    } else {
                        break;
                    }
                }
                if let Some(&(q, _)) = st.last() {
                    let cap = (n - pos as usize) as u32;
                    let v = runm.min(cap);
                    lpsv[pos as usize] = v;
                    spsv[pos as usize] = q;
                    if v > best[pos as usize] {
                        best[pos as usize] = v;
                        src[pos as usize] = q;
                    }
                }
                st.push((pos, runm));
            }
            st.clear();
            for k in (0..n).rev() {
                let pos = sa[k];
                let mut runm = if k + 1 < n { lcp[k + 1] } else { 0 };
                while let Some(&(q, rm)) = st.last() {
                    if q > pos {
                        runm = runm.min(rm);
                        st.pop();
                    } else {
                        break;
                    }
                }
                if let Some(&(q, _)) = st.last() {
                    let cap = (n - pos as usize) as u32;
                    let v = runm.min(cap);
                    lnsv[pos as usize] = v;
                    snsv[pos as usize] = q;
                    let cur = best[pos as usize];
                    // larger match wins; tie -> nearer row
                    let better = if v > cur {
                        true
                    } else if v == cur && v > 0 && src[pos as usize] != u32::MAX {
                        let r0 = isa[pos as usize] as i64;
                        let dold = (isa[src[pos as usize] as usize] as i64 - r0).abs();
                        let dnew = (isa[q as usize] as i64 - r0).abs();
                        dnew < dold
                    } else {
                        false
                    };
                    if better {
                        best[pos as usize] = v;
                        src[pos as usize] = q;
                    }
                }
                st.push((pos, runm));
            }
        }
        // spot-check LPF on a few positions by direct comparison
        for &pos in &[1usize, n / 3, n / 2, (2 * n) / 3, n - 2] {
            let bl = best[pos] as usize;
            if bl > 0 {
                let s = src[pos] as usize;
                assert!(s < pos);
                assert_eq!(&t[s..s + bl], &t[pos..pos + bl]);
                assert!(pos + bl == n || t[s + bl] != t[pos + bl]);
            }
        }
        let blk = Blk { n, l, t, isa, run, cnt0, psi };
        let mut verify = (0u64, 0u64, 0u64);

        // ---- byte-level greedy parse ----
        let mut z = 0u64;
        let mut lits = 0u64;
        let mut agg = vec![Agg::default(); NCL + 1];
        let mut pos = 0usize;
        while pos < n {
            let bl = best[pos] as usize;
            z += 1;
            if bl == 0 {
                lits += 1;
                pos += 1;
                continue;
            }
            let s = src[pos] as usize;
            let d0 = blk.isa[pos] as i64 - blk.isa[s] as i64;
            let r = run_copy(&blk, s, pos, bl, &mut verify);
            add(&mut agg[lcls(bl)], &r, bl, d0);
            add(&mut agg[NCL], &r, bl, d0);
            pos += bl;
        }

        // ---- visit-aligned parse in Open's frame ----
        let mut vpos: Vec<u32> = (0..n as u32).filter(|&q| retained[blk.isa[q as usize] as usize]).collect();
        assert_eq!(vpos.len(), m);
        assert_eq!(vpos[0], 0);
        vpos.push(n as u32);
        let mut vagg = vec![Agg::default(); NCL + 1];
        let mut vskip = 0u64; // visits inside visit-aligned copies (full LZ77 match)
        let mut vskip_cf = 0u64; // visits inside the constant-offset (break-free) prefix
        let mut vcopies_cf = 0u64;
        let mut vskip_cf15 = 0u64; // same, |d0| <= 15
        let mut vcopies_cf15 = 0u64;
        let mut res_breakfree = 0u64; // visit copies whose resume row is break-free (b_l' = a_l' + d0)
        let mut res_src_ret = 0u64; // ... and a_l' is a retained row (a source visit)
        let mut src_start_ret = 0u64; // source start row a_0 retained
        let mut vool_res = [0u64; NG]; // copies whose resume step (to b_l') is out of line
        let mut vhist = [0u64; 10]; // skipped visits per copy: 1,2-3,4-7,8-15,16-31,32-63,64-127,128+
        let mut i = 0usize;
        while i < m {
            let o = vpos[i] as usize;
            let bl = best[o] as usize;
            if bl == 0 {
                i += 1;
                continue;
            }
            // j = max visit index with vpos[j] <= o + bl
            let lim = (o + bl) as u32;
            let mut j = i;
            while j + 1 <= m && vpos[j + 1] <= lim {
                j += 1;
            }
            if j == i {
                i += 1;
                continue;
            }
            let lp = vpos[j] as usize - o; // copy length in Open's frame
            let s = src[o] as usize;
            let d0 = blk.isa[o] as i64 - blk.isa[s] as i64;
            let r = run_copy(&blk, s, o, lp, &mut verify);
            add(&mut vagg[lcls(lp)], &r, lp, d0);
            add(&mut vagg[NCL], &r, lp, d0);
            let h = (j - i) as u64;
            vskip += h;
            let hc = match h {
                1 => 0,
                2..=3 => 1,
                4..=7 => 2,
                8..=15 => 3,
                16..=31 => 4,
                32..=63 => 5,
                64..=127 => 6,
                _ => 7,
            };
            vhist[hc] += 1;
            if retained[blk.isa[s] as usize] {
                src_start_ret += 1;
            }
            if j < m {
                // the resume step k = lp-1 -> lp
                if lp >= 1 && o + lp < n {
                    let a1 = blk.isa[s + lp] as usize;
                    let b1 = blk.isa[o + lp] as usize;
                    let g = geo(&blk, a1, b1);
                    for x in 0..NG {
                        if g[x] {
                            vool_res[x] += 1;
                        }
                    }
                    if r.first_break.is_none() {
                        res_breakfree += 1;
                        assert_eq!(b1 as i64 - a1 as i64, d0);
                        if retained[a1] {
                            res_src_ret += 1;
                        }
                    }
                }
            }
            // constant-offset prefix: rows b_0..b_kb equal a + d0, b_{kb+1} does not
            let kb = r.first_break.map(|f| f as usize).unwrap_or(lp);
            let lim2 = (o + kb) as u32;
            let mut j2 = i;
            while j2 + 1 <= m && vpos[j2 + 1] <= lim2 {
                j2 += 1;
            }
            if j2 > i {
                vcopies_cf += 1;
                vskip_cf += (j2 - i) as u64;
                if d0.abs() <= 15 {
                    vcopies_cf15 += 1;
                    vskip_cf15 += (j2 - i) as u64;
                }
            }
            i = j;
        }
        // ---- constant-offset (co-travel) greedy oracles in Open's frame ----
        // rr: retained rank of every row (rows before it that are retained)
        let mut rr = vec![0u32; n];
        {
            let mut c = 0u32;
            for x in 0..n {
                rr[x] = c;
                if retained[x] {
                    c += 1;
                }
            }
        }
        // co-travel prefix from target position o with source s: first k whose next rows break the offset
        let cotravel = |s: usize, o: usize, lm: usize| -> usize {
            let d0 = blk.isa[o] as i64 - blk.isa[s] as i64;
            let mut k = 0usize;
            while k < lm && o + k + 1 < n {
                let a1 = blk.isa[s + k + 1] as usize;
                let b1 = blk.isa[o + k + 1] as usize;
                if b1 as i64 - a1 as i64 != d0 || a1 == p || b1 == p {
                    break;
                }
                k += 1;
            }
            k // rows b_0..b_k equal a + d0
        };
        // visit index of each text position that is a visit (u32::MAX otherwise)
        let mut vidx = vec![u32::MAX; n];
        for (q, &ps) in vpos[..m].iter().enumerate() {
            vidx[ps as usize] = q as u32;
        }
        const NV: usize = 7;
        const TH: [usize; 4] = [1, 2, 4, 8];
        let mut cf_copies = [[0u64; 4]; NV];
        let mut cf_skip = [[0u64; 4]; NV];
        let mut cf_bytes = [[0u64; 4]; NV];
        let mut cf_lit_skip = [[0u64; 4]; NV]; // skipped visits that are literal (1-byte) words
        let wlen = |q: usize| (vpos[q + 1] - vpos[q]) as u64;
        for v in 0..NV {
            for (ti, &th) in TH.iter().enumerate() {
                let mut copied = vec![false; m]; // visit q inside an earlier copy (never walked)
                let mut i = 0usize;
                while i < m {
                    let o = vpos[i] as usize;
                    let b0 = blk.isa[o] as usize;
                    let mut bestj = i;
                    for side in 0..2 {
                        let (lm, sq) = if side == 0 { (lpsv[o] as usize, spsv[o]) } else { (lnsv[o] as usize, snsv[o]) };
                        if lm == 0 || sq == u32::MAX {
                            continue;
                        }
                        let s = sq as usize;
                        let a0 = blk.isa[s] as usize;
                        let ok = match v {
                            0 => true,
                            _ => {
                                let ret = retained[a0] && a0 != p;
                                let dr = (rr[b0] as i64 - rr[a0] as i64).abs();
                                let walked = ret && vidx[s] != u32::MAX && !copied[vidx[s] as usize];
                                let line16 = (rr[a0] >> 4) == (rr[b0] >> 4);
                                let line8 = (rr[a0] >> 3) == (rr[b0] >> 3);
                                ret && dr <= 15
                                    && match v {
                                        1 => true,
                                        2 => walked,
                                        3 => line16,
                                        4 => walked && line16,
                                        5 => line8,
                                        _ => walked && line8,
                                    }
                            }
                        };
                        if !ok {
                            continue;
                        }
                        let kb = cotravel(s, o, lm);
                        let lim = (o + kb) as u32;
                        let mut j = i;
                        while j + 1 <= m && vpos[j + 1] <= lim {
                            j += 1;
                        }
                        if j > bestj {
                            bestj = j;
                        }
                    }
                    if bestj - i >= th {
                        cf_copies[v][ti] += 1;
                        cf_skip[v][ti] += (bestj - i) as u64;
                        cf_bytes[v][ti] += (vpos[bestj] - vpos[i]) as u64;
                        for q in i..bestj {
                            copied[q] = true;
                            if wlen(q) == 1 {
                                cf_lit_skip[v][ti] += 1;
                            }
                        }
                        i = bestj;
                    } else {
                        i += 1;
                    }
                }
            }
        }
        let mat = |a: &[[u64; 4]; NV]| a.iter().map(|r| format!("[{}]", j(r))).collect::<Vec<_>>().join(",");
        let lit_visits = (0..m).filter(|&q| wlen(q) == 1).count();
        let cfjs = format!(
            "\"cf\":{{\"copies\":[{}],\"skip\":[{}],\"bytes\":[{}],\"lit_skip\":[{}],\"lit_visits\":{}}}",
            mat(&cf_copies), mat(&cf_skip), mat(&cf_bytes), mat(&cf_lit_skip), lit_visits
        );
        let cls = |v: &Vec<Agg>| v.iter().map(|a| a.js()).collect::<Vec<_>>().join(",");
        println!(
            "{{\"sset\":\"{sset}\",\"id\":{id},\"n\":{n},\"r\":{r_runs},\"m\":{m},\"z\":{z},\"lits\":{lits},\"verify\":[{},{},{}],\"byte\":[{}],\"visit\":[{}],\"vskip\":{vskip},\"vskip_cf\":{vskip_cf},\"vcopies_cf\":{vcopies_cf},\"vskip_cf15\":{vskip_cf15},\"vcopies_cf15\":{vcopies_cf15},\"res_breakfree\":{res_breakfree},\"res_src_ret\":{res_src_ret},\"src_start_ret\":{src_start_ret},\"vool_res\":[{}],\"vhist\":[{}],{}}}",
            verify.0, verify.1, verify.2, cls(&agg), cls(&vagg), j(&vool_res),
            vhist.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","), cfjs
        );
    }
}
