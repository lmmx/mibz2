//! Registered count-only pricing of factored (`L -> C -> W`) and multi-context wavefront
//! acquisition (`registration.md`, "Factored and multi-context pricing"). Exact counts, no timing:
//! full `LF`/`FL` arrays are used freely here because nothing in this module is a priced arm.
//!
//! - `D1(W)`: `(r - 1)` seed tests plus pair moves until each seed hits an interior gap of `W`.
//! - `F1`: `(r - 1)` seed tests, moves to interior gaps of `C = I(w[0])`, `B_C` (the `LF` steps that
//!   find every `L_C` run's landing row in `C`, i.e. building `rho_C`'s band shifts), and moves of
//!   the `L_C` boundaries on `rho_C`'s bands until they hit interior gaps of `W`.
//!
//! Exactness: the second stage's hits must equal the direct wavefront's hits on every `W`.

pub struct Bwt {
    pub n: usize,
    pub lf: Vec<u32>,
    pub fl: Vec<u32>,
    pub f: Vec<u8>,
    pub starts: [u32; 257],
    pub run_starts: Vec<u32>,
}

pub fn bwt_of(l: &[u8]) -> Bwt {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut starts = [0u32; 257];
    for c in 0..256 {
        starts[c + 1] = starts[c] + counts[c];
    }
    let mut cur = [0u32; 256];
    cur.copy_from_slice(&starts[..256]);
    let mut lf = vec![0u32; n];
    for (i, &b) in l.iter().enumerate() {
        lf[i] = cur[usize::from(b)];
        cur[usize::from(b)] += 1;
    }
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    for (i, &j) in lf.iter().enumerate() {
        fl[j as usize] = i as u32;
        f[j as usize] = l[i];
    }
    let mut run_starts = vec![0u32];
    for i in 1..n {
        if l[i] != l[i - 1] {
            run_starts.push(i as u32);
        }
    }
    Bwt {
        n,
        lf,
        fl,
        f,
        starts,
        run_starts,
    }
}

/// Direct wavefront to interior gaps of `[lo, hi)`: returns `(moves, sorted hit gaps)`.
fn wave_to(b: &Bwt, seeds: &[u32], lo: u32, hi: u32) -> (u64, Vec<u32>) {
    let mut moves = 0u64;
    let mut hits = Vec::new();
    for &g0 in seeds {
        let mut g = g0;
        loop {
            if g >= lo && g + 1 < hi {
                hits.push(g);
                break;
            }
            let g1 = g as usize + 1;
            if g1 >= b.n || b.f[g as usize] != b.f[g1] || b.fl[g1] != b.fl[g as usize] + 1 {
                break;
            }
            g = b.fl[g as usize];
            moves += 1;
        }
    }
    hits.sort_unstable();
    (moves, hits)
}

pub struct FactoredRow {
    pub seeds: u64,
    pub c_len: u64,
    pub moves_to_c: u64,
    pub r_lc: u64,
    pub b_c: u64,
    /// Per context `W_j` (top trigrams of `C` by size): `(|W_j|, direct moves, C -> W_j moves)`.
    pub ctx: Vec<(u64, u64, u64)>,
}

/// Prices factored and multi-context acquisition for the top `kmax` trigrams of `C = I(c0)`,
/// where `c0` is the first letter of the block's top trigram `[l3, r3)`.
pub fn price_block(l: &[u8], l3: u32, r3: u32, kmax: usize) -> FactoredRow {
    let b = bwt_of(l);
    let n = b.n as u32;
    let seeds: Vec<u32> = b.run_starts[1..].iter().map(|&u| u - 1).collect();
    let c0 = b.f[l3 as usize];
    let (clo, chi) = (b.starts[usize::from(c0)], b.starts[usize::from(c0) + 1]);
    assert!(
        clo <= l3 && r3 <= chi,
        "top trigram outside its first-letter interval"
    );

    // Contexts: trigram intervals inside C, by size descending then lo ascending.
    let mut tri: Vec<(u32, u32)> = Vec::new();
    let key = |i: u32| {
        let r1 = b.fl[i as usize];
        (
            b.f[i as usize],
            b.f[r1 as usize],
            b.f[b.fl[r1 as usize] as usize],
        )
    };
    let mut i = clo;
    while i < chi {
        let k0 = key(i);
        let mut j = i + 1;
        while j < chi && key(j) == k0 {
            j += 1;
        }
        tri.push((i, j));
        i = j;
    }
    tri.sort_unstable_by(|a, z| (z.1 - z.0).cmp(&(a.1 - a.0)).then(a.0.cmp(&z.0)));
    assert_eq!(
        tri[0],
        (l3, r3),
        "top trigram of C is not the block's top trigram"
    );
    tri.truncate(kmax);

    // Stage 1: L -> C.
    let (moves_to_c, c_hits) = wave_to(&b, &seeds, clo, chi);
    // L_C runs: C rows split at the stage-1 hit gaps. B_C: LF steps from each run start back to C.
    let mut run_lo: Vec<u32> = vec![clo];
    run_lo.extend(c_hits.iter().map(|&g| g + 1));
    let clen = (chi - clo) as usize;
    let mut band_of = vec![u32::MAX; clen];
    let mut shift: Vec<u32> = Vec::with_capacity(run_lo.len());
    let mut b_c = 0u64;
    for (ri, &u) in run_lo.iter().enumerate() {
        let w = run_lo.get(ri + 1).copied().unwrap_or(chi) - u;
        let mut j = u;
        loop {
            j = b.lf[j as usize];
            b_c += 1;
            if j >= clo && j < chi {
                break;
            }
        }
        // F_C band [j, j + w) of rho_C, shift u - j.
        for x in j..j + w {
            band_of[(x - clo) as usize] = ri as u32;
        }
        shift.push(u.wrapping_sub(j));
    }
    // Stage 2 per context: move L_C boundaries (the stage-1 hits) on rho_C's bands to W_j.
    let mut ctx = Vec::with_capacity(tri.len());
    for &(wlo, whi) in &tri {
        let (direct_moves, direct_hits) = wave_to(&b, &seeds, wlo, whi);
        let mut moves2 = 0u64;
        let mut hits2 = Vec::new();
        for &g0 in &c_hits {
            let mut g = g0;
            loop {
                if g >= wlo && g + 1 < whi {
                    hits2.push(g);
                    break;
                }
                let (x, y) = ((g - clo) as usize, (g + 1 - clo) as usize);
                if y >= clen || band_of[x] != band_of[y] {
                    break;
                }
                g = g.wrapping_add(shift[band_of[x] as usize]);
                moves2 += 1;
            }
        }
        hits2.sort_unstable();
        assert_eq!(
            hits2, direct_hits,
            "factored hits differ from direct on W=[{wlo},{whi})"
        );
        ctx.push((u64::from(whi - wlo), direct_moves, moves2));
    }
    let _ = n;
    FactoredRow {
        seeds: seeds.len() as u64,
        c_len: u64::from(chi - clo),
        moves_to_c,
        r_lc: run_lo.len() as u64,
        b_c,
        ctx,
    }
}
