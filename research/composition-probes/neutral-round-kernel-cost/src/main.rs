//! Journal T15 (2026-12-08 routing-and-spelling): one recompression round of the live interval
//! exchange as a band-level kernel, O(d) a round (plus a sort of the image order and a binary
//! search per composite piece), with the itinerary observable attached (18:12Z).
//!
//! A band is a maximal interval of live rows with consecutive images and equal itinerary word.
//! Itinerary words are compared by (polynomial hash mod 2^61 - 1, base^length).
//!
//! Modes:
//!   check CASES.json      replay the Python reference's cases under its bipartition stream;
//!                          compare R, D, productions and fallbacks, and (n <= 5000) the row-level
//!                          first return after every round.
//!   wiki FILE.bz2 OUT.jsonl POLICY TRIES [MAX_BLOCKS]
//!                          time the whole recompression of every block of >= 65,536 rows.
//!   clock                  dependent-add chain: effective cycles per ns of this core.

use std::hint::black_box;
use std::time::Instant;

const M61: u64 = (1u64 << 61) - 1;
const BASE: u64 = 0x1f3a_9c5e_77d1_2b4b % M61;

#[inline(always)]
fn mulm(a: u64, b: u64) -> u64 {
    let z = (a as u128) * (b as u128);
    let lo = (z as u64) & M61;
    let hi = (z >> 61) as u64;
    let s = lo + hi;
    if s >= M61 {
        s - M61
    } else {
        s
    }
}
#[inline(always)]
fn addm(a: u64, b: u64) -> u64 {
    let s = a + b;
    if s >= M61 {
        s - M61
    } else {
        s
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Obs {
    h: u64,
    p: u64,
}
#[inline(always)]
fn cat(a: Obs, b: Obs) -> Obs {
    Obs {
        h: addm(mulm(a.h, b.p), b.h),
        p: mulm(a.p, b.p),
    }
}
fn power(a: Obs, mut k: u32) -> Obs {
    let mut acc: Option<Obs> = None;
    let mut sq = a;
    // concatenation of equal words commutes, so binary powering is exact
    while k > 0 {
        if k & 1 == 1 {
            acc = Some(match acc {
                None => sq,
                Some(x) => cat(x, sq),
            });
        }
        k >>= 1;
        if k > 0 {
            sq = cat(sq, sq);
        }
    }
    acc.expect("k >= 1")
}
fn label_obs(label: u64) -> Obs {
    Obs {
        h: (label + 1) % M61,
        p: BASE,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Band {
    src: u32,
    w: u32,
    img: u32,
    obs: Obs,
}

#[derive(Clone, Copy, Debug)]
struct Atom {
    lo: u32,
    hi: u32,
    a: u32, // the band whose image contains the atom
    b: u32, // the band whose source contains the atom
    fl: u8, // bit0: lo is a corner, bit1: hi is a corner
}

struct SplitMix(u64);
impl SplitMix {
    #[inline(always)]
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Python: rng.random() < 0.5 with random() = (next >> 11) * 2^-53
    #[inline(always)]
    fn half(&mut self) -> bool {
        (self.next() >> 63) == 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Policy {
    C1,
    Stretch,
    Full,
}

#[derive(Default)]
struct Ws {
    ord: Vec<u32>,
    atoms: Vec<Atom>,
    src_atom: Vec<u32>,
    img_atom: Vec<u32>,
    p: Vec<u8>,
    best_p: Vec<u8>,
    sel: Vec<u8>,
    rb: Vec<u32>,
    interior: Vec<(u32, u32, u32)>, // (mass, first atom, last atom + 1)
    whole_touch: Vec<(u32, u32)>,
    out: Vec<Band>,
    lo_keys: Vec<u32>,
    rkeys: Vec<u64>,
    rtmp: Vec<u64>,
}

#[derive(Default, Clone, Copy, Debug)]
struct RoundInfo {
    block: bool,
    prods: u64,
    fallback: bool,
    removed: u32,
}

/// Bands in image order: an LSD radix sort on the image start (two 11-bit passes cover m < 2^22).
fn image_order(bands: &[Band], m: u32, ws: &mut Ws) {
    let d = bands.len();
    ws.ord.clear();
    if d < 256 || m >= 1 << 22 {
        ws.ord.extend(0..d as u32);
        ws.ord.sort_unstable_by_key(|&k| bands[k as usize].img);
        return;
    }
    let keys = &mut ws.rkeys;
    keys.clear();
    keys.extend(
        bands
            .iter()
            .enumerate()
            .map(|(k, b)| ((b.img as u64) << 32) | k as u64),
    );
    let tmp = &mut ws.rtmp;
    tmp.clear();
    tmp.resize(d, 0);
    for pass in 0..2 {
        let sh = 32 + 11 * pass;
        let mut cnt = [0u32; 2048];
        for &k in keys.iter() {
            cnt[((k >> sh) & 2047) as usize] += 1;
        }
        let mut acc = 0u32;
        for c in cnt.iter_mut() {
            let v = *c;
            *c = acc;
            acc += v;
        }
        for &k in keys.iter() {
            let b = ((k >> sh) & 2047) as usize;
            tmp[cnt[b] as usize] = k;
            cnt[b] += 1;
        }
        std::mem::swap(keys, tmp);
    }
    ws.ord.extend(keys.iter().map(|&k| k as u32));
}

/// The overlay of the top tiling (bands in source order) and the bottom tiling (bands in image
/// order): atoms in position order, each with its (A, B) and its corner flags.
fn overlay(bands: &[Band], m: u32, ws: &mut Ws) -> bool {
    let d = bands.len();
    ws.atoms.clear();
    ws.src_atom.clear();
    ws.src_atom.resize(d + 1, 0);
    ws.img_atom.clear();
    ws.img_atom.resize(d, 0);
    let (mut i, mut j, mut pos) = (0usize, 0usize, 0u32);
    let mut lo_corner = true;
    let mut has_self = false;
    ws.img_atom[ws.ord[0] as usize] = 0;
    loop {
        let sb = bands[i];
        let ib_k = ws.ord[j];
        let ib = bands[ib_k as usize];
        let src_end = sb.src + sb.w;
        let img_end = ib.img + ib.w;
        let next = src_end.min(img_end);
        let hi_corner = src_end == img_end;
        has_self |= ib_k == i as u32;
        ws.atoms.push(Atom {
            lo: pos,
            hi: next,
            a: ib_k,
            b: i as u32,
            fl: (lo_corner as u8) | ((hi_corner as u8) << 1),
        });
        if next == m {
            break;
        }
        let n_atoms = ws.atoms.len() as u32;
        if src_end == next {
            i += 1;
            ws.src_atom[i] = n_atoms;
        }
        if img_end == next {
            j += 1;
            ws.img_atom[ws.ord[j] as usize] = n_atoms;
        }
        pos = next;
        lo_corner = hi_corner;
    }
    ws.src_atom[d] = ws.atoms.len() as u32;
    has_self
}

/// Mass a bipartition removes under a policy (and, with `mark`, the selection itself).
fn evaluate(ws: &mut Ws, pbits: &[u8], policy: Policy, mark: bool) -> u64 {
    let atoms = &ws.atoms;
    if mark {
        ws.sel.clear();
        ws.sel.resize(atoms.len(), 0);
    }
    match policy {
        Policy::Full | Policy::C1 => {
            let mut mass = 0u64;
            for (t, at) in atoms.iter().enumerate() {
                let cand = pbits[at.a as usize] != 0 && pbits[at.b as usize] == 0;
                let ok = cand && (policy == Policy::Full || at.fl != 0);
                if ok {
                    mass += (at.hi - at.lo) as u64;
                    if mark {
                        ws.sel[t] = 1;
                    }
                }
            }
            mass
        }
        Policy::Stretch => {
            ws.interior.clear();
            ws.whole_touch.clear();
            let mut base = 0u64;
            let mut nwhole = 0usize;
            let mut active = false;
            let (mut r_lo_c, mut r_mass, mut r_first) = (false, 0u32, 0u32);
            let mut last_hi_c = false;
            let n = atoms.len();
            for t in 0..=n {
                let (cand, at) = if t < n {
                    let at = atoms[t];
                    (
                        pbits[at.a as usize] != 0 && pbits[at.b as usize] == 0,
                        Some(at),
                    )
                } else {
                    (false, None)
                };
                let extend = cand && active && (at.unwrap().fl & 1) == 0;
                if active && !extend {
                    // close the run [r_first, t)
                    if r_lo_c || last_hi_c {
                        base += r_mass as u64;
                        if r_lo_c && last_hi_c {
                            nwhole += 1;
                        }
                        if mark {
                            ws.whole_touch.push((r_first, t as u32));
                        }
                    } else {
                        ws.interior.push((r_mass, r_first, t as u32));
                    }
                    active = false;
                }
                if cand {
                    let at = at.unwrap();
                    if !active {
                        active = true;
                        r_lo_c = at.fl & 1 != 0;
                        r_mass = 0;
                        r_first = t as u32;
                    }
                    r_mass += at.hi - at.lo;
                    last_hi_c = at.fl & 2 != 0;
                }
            }
            let k = nwhole.min(ws.interior.len());
            let mut extra = 0u64;
            if mark {
                // Python: interior.sort(key=mass, reverse=True) is stable: ties keep position order
                if k > 0 && k < ws.interior.len() {
                    ws.interior
                        .select_nth_unstable_by(k - 1, |x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
                }
                for &(ms, f, l) in ws.interior[..k].iter() {
                    extra += ms as u64;
                    for t in f..l {
                        ws.sel[t as usize] = 1;
                    }
                }
                for &(f, l) in ws.whole_touch.iter() {
                    for t in f..l {
                        ws.sel[t as usize] = 1;
                    }
                }
            } else if k > 0 {
                if k < ws.interior.len() {
                    ws.interior
                        .select_nth_unstable_by(k - 1, |x, y| y.0.cmp(&x.0));
                }
                extra = ws.interior[..k].iter().map(|x| x.0 as u64).sum();
            }
            base + extra
        }
    }
}

#[inline(always)]
fn push_piece(out: &mut Vec<Band>, src: u32, img: u32, w: u32, obs: Obs) {
    if let Some(last) = out.last_mut() {
        if last.img + last.w == img && last.obs == obs {
            debug_assert_eq!(last.src + last.w, src);
            last.w += w;
            return;
        }
    }
    out.push(Band { src, w, img, obs });
}

#[cfg(debug_assertions)]
fn atom_at_dbg(ws: &Ws, pos: u32) -> usize {
    ws.atoms.partition_point(|a| a.lo <= pos) - 1
}
#[cfg(not(debug_assertions))]
fn atom_at_dbg(_: &Ws, _: u32) -> usize {
    0
}
#[inline(always)]
fn atom_at(ws: &Ws, pos: u32) -> usize {
    ws.lo_keys.partition_point(|&lo| lo <= pos) - 1
}

/// One round: a block round if any band overlaps its own image, else a pair round chosen from
/// `tries` bipartitions (plus the reference's `full` fallback). Returns the new band list in `ws.out`.
static PH: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];
fn ph(i: usize, t: &mut Instant) {
    let now = Instant::now();
    PH[i].fetch_add(
        (now - *t).as_nanos() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
    *t = now;
}
fn round(
    bands: &[Band],
    m: u32,
    ws: &mut Ws,
    policy: Policy,
    tries: usize,
    rng: &mut SplitMix,
) -> RoundInfo {
    let d = bands.len();
    let mut tph = Instant::now();
    image_order(bands, m, ws);
    ph(0, &mut tph);
    let has_self = overlay(bands, m, ws);
    ph(1, &mut tph);
    let mut info = RoundInfo::default();
    ws.out.clear();
    let natoms = ws.atoms.len();
    if has_self {
        info.block = true;
        ws.sel.clear();
        ws.sel.extend(ws.atoms.iter().map(|a| (a.a == a.b) as u8));
    } else {
        ws.p.resize(d, 0);
        ws.best_p.resize(d, 0);
        let mut best: Option<u64> = None;
        if tries == 1 {
            for k in 0..d {
                ws.p[k] = rng.half() as u8;
            }
            let p = std::mem::take(&mut ws.p);
            let mass = evaluate(ws, &p, policy, true);
            ws.p = p;
            best = Some(mass);
            ws.best_p.copy_from_slice(&ws.p);
        }
        for _ in 0..if tries == 1 { 0 } else { tries } {
            for k in 0..d {
                ws.p[k] = rng.half() as u8;
            }
            let p = std::mem::take(&mut ws.p);
            let mass = evaluate(ws, &p, policy, false);
            ws.p = p;
            if best.map_or(true, |b| mass > b) {
                best = Some(mass);
                ws.best_p.copy_from_slice(&ws.p);
            }
        }
        let mut pol = policy;
        if best == Some(0) {
            info.fallback = true;
            for _ in 0..tries {
                for k in 0..d {
                    ws.p[k] = rng.half() as u8;
                }
                let p = std::mem::take(&mut ws.p);
                let mass = evaluate(ws, &p, Policy::Full, false);
                ws.p = p;
                if mass > best.unwrap() {
                    best = Some(mass);
                    ws.best_p.copy_from_slice(&ws.p);
                    pol = Policy::Full;
                }
            }
        }
        if !(tries == 1 && !info.fallback) {
            let bp = std::mem::take(&mut ws.best_p);
            evaluate(ws, &bp, pol, true);
            ws.best_p = bp;
        }
    }
    ph(2, &mut tph);
    // removed-before prefix over atoms
    ws.rb.clear();
    ws.rb.reserve(natoms);
    let mut acc = 0u32;
    let mut nsel = 0u64;
    for t in 0..natoms {
        ws.rb.push(acc);
        if ws.sel[t] != 0 {
            acc += ws.atoms[t].hi - ws.atoms[t].lo;
            nsel += 1;
        }
    }
    info.removed = acc;
    if info.block {
        ws.lo_keys.clear();
        ws.lo_keys.extend(ws.atoms.iter().map(|a| a.lo));
    }
    ph(3, &mut tph);
    let mut out = std::mem::take(&mut ws.out);
    if !info.block {
        info.prods = nsel;
        for k in 0..d {
            let b = bands[k];
            let s = b.img as i64 - b.src as i64;
            let end = b.src + b.w;
            let mut x = b.src;
            let mut sg = ws.src_atom[k] as usize;
            let mut tg = ws.img_atom[k] as usize;
            while x < end {
                let sa = ws.atoms[sg];
                let ta = ws.atoms[tg];
                debug_assert!(sa.b as usize == k && ta.a as usize == k);
                let s_end = sa.hi;
                let t_end = (ta.hi as i64 - s) as u32;
                let x1 = s_end.min(t_end);
                if ws.sel[sg] == 0 {
                    let nsrc = x - ws.rb[sg];
                    let y = (x as i64 + s) as u32;
                    if ws.sel[tg] == 0 {
                        push_piece(&mut out, nsrc, y - ws.rb[tg], x1 - x, b.obs);
                    } else {
                        // J_B holds no selected atom (B is in Q), so the removed-before count is
                        // constant on J_B: read it at J_B's first atom, no search
                        let bb = bands[ta.b as usize];
                        let z = (y as i64 + bb.img as i64 - bb.src as i64) as u32;
                        let rho0 = ws.img_atom[ta.b as usize] as usize;
                        debug_assert!(
                            ws.sel[atom_at_dbg(ws, z)] == 0
                                && ws.rb[atom_at_dbg(ws, z)] == ws.rb[rho0]
                        );
                        push_piece(&mut out, nsrc, z - ws.rb[rho0], x1 - x, cat(b.obs, bb.obs));
                    }
                }
                if s_end == x1 {
                    sg += 1;
                }
                if t_end == x1 {
                    tg += 1;
                }
                x = x1;
            }
        }
    } else {
        let mut prods = 0u64;
        for k in 0..d {
            let b = bands[k];
            let s = b.img as i64 - b.src as i64;
            let w = b.w as i64;
            let a = b.src as i64;
            if s.abs() >= w {
                let sg = ws.src_atom[k] as usize;
                let tg = ws.img_atom[k] as usize;
                push_piece(&mut out, b.src - ws.rb[sg], b.img - ws.rb[tg], b.w, b.obs);
                continue;
            }
            if s == 0 {
                continue; // a band of fixed rows: wholly its own self-atom, removed, no survivor
            }
            // survivors: the strip I \ J, of width |s|, each leaving after 'steps' applications
            let (lo, hi) = if s > 0 {
                (a, a + s)
            } else {
                (a + w + s, a + w)
            };
            let steps = |x: i64| -> i64 {
                if s > 0 {
                    (a + w - x + s - 1) / s
                } else {
                    (x - a) / (-s) + 1
                }
            };
            let k_lo = steps(lo);
            let split = if s > 0 {
                let ks = k_lo - 1;
                a + w - ks * s
            } else {
                a + ((lo - a) / (-s) + 1) * (-s)
            };
            let mut pieces = [(lo, hi, k_lo), (0, 0, 0)];
            let mut np = 1;
            if split > lo && split < hi {
                pieces[0] = (lo, split, k_lo);
                pieces[1] = (split, hi, steps(split));
                np = 2;
            }
            for &(p0, p1, st) in pieces[..np].iter() {
                debug_assert!(steps(p1 - 1) == st);
                let y = (p0 + st * s) as u32;
                let sa = atom_at(ws, p0 as u32);
                let ta = atom_at(ws, y);
                debug_assert!(ws.sel[sa] == 0 && ws.sel[ta] == 0);
                let obs = if st == 1 {
                    b.obs
                } else {
                    power(b.obs, st as u32)
                };
                if st >= 2 {
                    prods += 1;
                }
                push_piece(
                    &mut out,
                    p0 as u32 - ws.rb[sa],
                    y - ws.rb[ta],
                    (p1 - p0) as u32,
                    obs,
                );
            }
            if np == 2 && pieces[0].2 == pieces[1].2 {
                unreachable!()
            }
        }
        info.prods = prods;
    }
    ws.out = out;
    ph(4, &mut tph);
    info
}

fn bands_from_rows(perm: &[u32], obs: &[Obs]) -> Vec<Band> {
    let mut out: Vec<Band> = Vec::new();
    for x in 0..perm.len() {
        push_piece(&mut out, x as u32, perm[x], 1, obs[x]);
    }
    out
}

struct RunOut {
    r: usize,
    d: Vec<u32>,
    prods: u64,
    fb: u32,
    blocks: u32,
    round_ns: Vec<u64>,
}

/// Row-level reference: first return to the complement of U, itinerary accumulated.
fn row_induce(f: &[u32], obs: &[Obs], removed: &[bool]) -> (Vec<u32>, Vec<Obs>) {
    let m = f.len();
    let mut newpos = vec![u32::MAX; m];
    let mut c = 0u32;
    for x in 0..m {
        if !removed[x] {
            newpos[x] = c;
            c += 1;
        }
    }
    let mut g = Vec::with_capacity(c as usize);
    let mut o = Vec::with_capacity(c as usize);
    for x in 0..m {
        if removed[x] {
            continue;
        }
        let mut y = f[x] as usize;
        let mut acc = obs[x];
        while removed[y] {
            acc = cat(acc, obs[y]);
            y = f[y] as usize;
        }
        g.push(newpos[y]);
        o.push(acc);
    }
    (g, o)
}

fn run_all(
    mut bands: Vec<Band>,
    mut m: u32,
    policy: Policy,
    tries: usize,
    rng: &mut SplitMix,
    rowcheck: Option<(Vec<u32>, Vec<Obs>)>,
    cap: usize,
) -> RunOut {
    let mut ws = Ws::default();
    let mut out = RunOut {
        r: 0,
        d: vec![],
        prods: 0,
        fb: 0,
        blocks: 0,
        round_ns: vec![],
    };
    let mut rows = rowcheck;
    while m > 1 && out.r < cap {
        out.d.push(bands.len() as u32);
        let t0 = Instant::now();
        let info = round(&bands, m, &mut ws, policy, tries, rng);
        let ns = t0.elapsed().as_nanos() as u64;
        out.round_ns.push(ns);
        out.prods += info.prods;
        out.fb += info.fallback as u32;
        out.blocks += info.block as u32;
        if let Some((f, o)) = rows.take() {
            let mut removed = vec![false; m as usize];
            for (t, a) in ws.atoms.iter().enumerate() {
                if ws.sel[t] != 0 {
                    for x in a.lo..a.hi {
                        removed[x as usize] = true;
                    }
                }
            }
            let (g, o2) = row_induce(&f, &o, &removed);
            let want = bands_from_rows(&g, &o2);
            assert_eq!(
                want, ws.out,
                "row-level first return differs at round {}",
                out.r
            );
            rows = Some((g, o2));
        }
        m -= info.removed;
        std::mem::swap(&mut bands, &mut ws.out);
        out.r += 1;
    }
    out
}

// ---------------------------------------------------------------- check mode (tiny JSON reader)

fn parse_cases(
    text: &str,
) -> Vec<(
    String,
    Vec<u32>,
    Vec<u64>,
    String,
    u64,
    usize,
    Vec<u32>,
    u64,
    u32,
    usize,
)> {
    // one case a line: name|perm csv|labels csv|policy|seed|R|D csv|prods|fb
    let mut out = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('|').collect();
        let csv = |s: &str| -> Vec<u64> {
            s.split(',')
                .filter(|x| !x.is_empty())
                .map(|x| x.parse().unwrap())
                .collect()
        };
        out.push((
            f[0].to_string(),
            csv(f[1]).into_iter().map(|x| x as u32).collect(),
            csv(f[2]),
            f[3].to_string(),
            f[4].parse().unwrap(),
            f[5].parse().unwrap(),
            csv(f[6]).into_iter().map(|x| x as u32).collect(),
            f[7].parse().unwrap(),
            f[8].parse().unwrap(),
            f.get(9).map_or(16, |t| t.parse().unwrap()),
        ));
    }
    out
}

fn policy_of(s: &str) -> Policy {
    match s {
        "c1" => Policy::C1,
        "stretch" => Policy::Stretch,
        "full" => Policy::Full,
        _ => panic!("policy {s}"),
    }
}

fn check(path: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut bad = 0;
    for (name, perm, labels, pol, seed, r, d, prods, fb, tries) in parse_cases(&text) {
        let obs: Vec<Obs> = labels.iter().map(|&l| label_obs(l)).collect();
        let bands = bands_from_rows(&perm, &obs);
        let n = perm.len();
        let rowcheck = (n <= 5000).then(|| (perm.clone(), obs.clone()));
        let mut rng = SplitMix(seed);
        let o = run_all(
            bands,
            n as u32,
            policy_of(&pol),
            tries,
            &mut rng,
            rowcheck,
            1_000_000,
        );
        let ok = o.r == r && o.d == d && o.prods == prods && o.fb == fb;
        if !ok {
            bad += 1;
        }
        println!(
            "{} {:24} {:8} t{:2} n={:5} R {:3}/{:3} sumD {:6}/{:6} prods {:5}/{:5} fb {}/{} rowcheck {}",
            if ok { "OK  " } else { "DIFF" },
            name,
            pol,
            tries,
            n,
            o.r,
            r,
            o.d.iter().map(|&x| x as u64).sum::<u64>(),
            d.iter().map(|&x| x as u64).sum::<u64>(),
            o.prods,
            prods,
            o.fb,
            fb,
            if n <= 5000 { "every round" } else { "skipped" }
        );
    }
    println!("{} mismatches", bad);
    if bad > 0 {
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------- clock

fn clock() -> f64 {
    // dependent adds: one cycle each on every x86 core of the last decade
    let iters: u64 = 400_000_000;
    let mut best = f64::MAX;
    for _ in 0..5 {
        let mut x: u64 = black_box(1);
        let y: u64 = black_box(3);
        let t0 = Instant::now();
        for _ in 0..iters / 8 {
            unsafe {
                std::arch::asm!(
                    "add {x}, {y}", "add {x}, {y}", "add {x}, {y}", "add {x}, {y}",
                    "add {x}, {y}", "add {x}, {y}", "add {x}, {y}", "add {x}, {y}",
                    x = inout(reg) x, y = in(reg) y, options(nomem, nostack)
                );
            }
        }
        black_box(x);
        let ns = t0.elapsed().as_nanos() as f64;
        best = best.min(ns);
    }
    iters as f64 / best // cycles per ns = GHz
}

// ---------------------------------------------------------------- Wikidata

fn wiki(path: &str, outp: &str, pol: &str, tries: usize, max_blocks: usize) {
    use mibz2::stream::{Event, Scanner, SliceSource};
    use mibz2::{mtf, Kernels};
    use std::io::Write;
    let policy = policy_of(pol);
    let data = std::fs::read(path).unwrap();
    let kernels = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut out = std::fs::File::create(outp).unwrap();
    let ghz = clock();
    eprintln!("clock {:.3} GHz", ghz);
    let mut idx = 0usize;
    let (mut sum_k, mut sum_b, mut sum_r, mut sum_d) = (0f64, 0f64, 0u64, 0u64);
    loop {
        match sc.next(syms).unwrap() {
            Event::Done => break,
            Event::Block { symbols: b, .. } => {
                ll.clear();
                let mut counts = [0u32; 256];
                let n = mtf::mtf(&b, &mut ll, &mut counts, kernels).unwrap();
                ll.truncate(n);
                syms = b.syms;
                if n < 65536 {
                    continue;
                }
                if idx >= max_blocks {
                    break;
                }
                // initial bands from the runs of L: run [i, i+len) of c maps to C[c] + rank
                let t0 = Instant::now();
                let mut cstart = [0u32; 256];
                let mut acc = 0u32;
                for c in 0..256 {
                    cstart[c] = acc;
                    acc += counts[c];
                }
                let mut bands = Vec::new();
                let mut i = 0usize;
                let mut lab = 0u64;
                while i < n {
                    let c = ll[i];
                    let mut j = i + 1;
                    while j < n && ll[j] == c {
                        j += 1;
                    }
                    let img = cstart[c as usize];
                    cstart[c as usize] += (j - i) as u32;
                    bands.push(Band {
                        src: i as u32,
                        w: (j - i) as u32,
                        img,
                        obs: label_obs(lab),
                    });
                    lab += 1;
                    i = j;
                }
                let init_ns = t0.elapsed().as_nanos() as u64;
                let r = bands.len();
                let mut rng = SplitMix(0x5eed_0000 + idx as u64);
                let t1 = Instant::now();
                let o = run_all(bands, n as u32, policy, tries, &mut rng, None, 100_000);
                let total_ns = t1.elapsed().as_nanos() as u64;
                let sumd: u64 = o.d.iter().map(|&x| x as u64).sum();
                let maxd = *o.d.iter().max().unwrap_or(&0);
                let k_cyc = total_ns as f64 * ghz;
                let b_cyc = 1.279 * r as f64 * 24.0;
                sum_k += k_cyc;
                sum_b += b_cyc;
                sum_r += r as u64;
                sum_d += sumd;
                // per-round cost at the largest rounds (d >= r/2): ns per live band
                let (mut big_ns, mut big_d) = (0u64, 0u64);
                for (t, &dd) in o.d.iter().enumerate() {
                    if dd as usize * 2 >= r {
                        big_ns += o.round_ns[t];
                        big_d += dd as u64;
                    }
                }
                writeln!(
                    out,
                    "{{\"block\":{},\"n\":{},\"r\":{},\"R\":{},\"blocks\":{},\"fb\":{},\"sum_d\":{},\"max_d\":{},\"prods\":{},\"init_ns\":{},\"total_ns\":{},\"big_ns\":{},\"big_d\":{},\"ghz\":{:.4},\"policy\":\"{}\",\"tries\":{},\"d\":{:?},\"round_ns\":{:?}}}",
                    idx, n, r, o.r, o.blocks, o.fb, sumd, maxd, o.prods, init_ns, total_ns, big_ns, big_d, ghz, pol, tries, o.d, o.round_ns
                )
                .unwrap();
                eprintln!(
                    "block {idx:3} n {n:7} r {r:6} R {:3} sumd/r {:5.2} maxd/r {:4.2} prods/r {:5.3} ns/band-round {:6.2} K/B {:6.3}",
                    o.r,
                    sumd as f64 / r as f64,
                    maxd as f64 / r as f64,
                    o.prods as f64 / r as f64,
                    total_ns as f64 / sumd as f64,
                    k_cyc / b_cyc
                );
                idx += 1;
            }
        }
    }
    let names = [
        "image order",
        "overlay",
        "bipartition+selection",
        "removed prefix",
        "first return+merge",
    ];
    let tot: u64 = (0..5)
        .map(|i| PH[i].load(std::sync::atomic::Ordering::Relaxed))
        .sum();
    for i in 0..5 {
        let v = PH[i].load(std::sync::atomic::Ordering::Relaxed);
        eprintln!(
            "phase {:24} {:6.1}% {:7.2} cycles per band-round",
            names[i],
            100.0 * v as f64 / tot as f64,
            v as f64 * ghz / sum_d as f64
        );
    }
    eprintln!(
        "pooled {} blocks: sum K / sum B = {:.4}; sum_d/r = {:.3}; cycles per band-round {:.2}",
        idx,
        sum_k / sum_b,
        sum_d as f64 / sum_r as f64,
        sum_k / sum_d as f64
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("check") => check(&args[2]),
        Some("clock") => println!("{:.4} GHz", clock()),
        Some("wiki") => wiki(
            &args[2],
            &args[3],
            &args[4],
            args[5].parse().unwrap(),
            args.get(6).map_or(usize::MAX, |s| s.parse().unwrap()),
        ),
        _ => {
            eprintln!("usage: check CASES | clock | wiki FILE OUT POLICY TRIES [MAX]");
            std::process::exit(2)
        }
    }
}
