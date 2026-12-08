#![forbid(unsafe_code)]

mod corpora;
#[allow(dead_code)]
mod open1;
#[allow(dead_code)]
mod open2;
mod packed;
mod pairs;

use corpora::{extract_blocks, load_or_build_wikidata_bz2, sha256_hex, BlockCase};
use open1::{walk_perm, LanesArena, Open1Kernel};
use open2::LabelledPerm;
use packed::{PackedPerm, LEN_SHIFT, LINK};
use std::path::PathBuf;
use std::time::Instant;

const LIMIT: u32 = 16;
const TRAIN: std::ops::Range<usize> = 0..117;
const HELD: std::ops::Range<usize> = 117..233;
/// Spliced L3-regime maps: consecutive single-cycle blocks, at most this many rows each
const MAX_ROWS: u32 = 1 << 20;

/// Greedy consecutive groups whose spliced map stays below `MAX_ROWS` rows with codes that still
/// fit beside 20-bit links in shipped narrow edges; a group needs at least `MAX_ROWS / 2` rows
fn groups<T: std::borrow::Borrow<(LabelledPerm, usize, String)>>(ok: &[T]) -> Vec<&[T]> {
    let mut out = Vec::new();
    let mut s = 0;
    while s < ok.len() {
        let mut e = s + 1;
        let mut rows = ok[s].borrow().0.m;
        while e < ok.len() && rows + ok[e].borrow().0.m < MAX_ROWS {
            let refs: Vec<&LabelledPerm> = ok[s..=e].iter().map(|t| &t.borrow().0).collect();
            if packed::narrow(&packed::splice(&refs)).is_none() {
                break;
            }
            rows += ok[e].borrow().0.m;
            e += 1;
        }
        if rows >= MAX_ROWS / 2 {
            out.push(&ok[s..e]);
        }
        s = e;
    }
    out
}

struct Unit {
    perm: LabelledPerm,
    n: usize,
    want: String,
}

fn construct(blocks: &[BlockCase]) -> Vec<(LabelledPerm, usize, String)> {
    let mut k1 = Open1Kernel::default();
    blocks
        .iter()
        .map(|b| {
            let mut p = LabelledPerm::default();
            k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, LIMIT, &mut p);
            (p, b.n, b.expected_ibwt_sha256.clone())
        })
        .collect()
}

/// Whether the map's walk from `mark` returns to `mark` after exactly `m` steps with `n` bytes
fn single_cycle(p: &LabelledPerm, n: usize) -> bool {
    let mut u = p.mark as usize;
    let mut bytes = 0usize;
    for step in 0..p.m as usize {
        let (nx, c) = p.next_and_code(u);
        bytes += open2::word_slice(c as usize, &p.inline16, &p.lens, &p.spelling).len();
        u = nx as usize;
        if u == p.mark as usize {
            return step + 1 == p.m as usize && bytes == n;
        }
    }
    false
}

fn units(perms: Vec<(LabelledPerm, usize, String)>, l3: bool) -> Vec<Unit> {
    if !l3 {
        return perms
            .into_iter()
            .map(|(perm, n, want)| Unit { perm, n, want })
            .collect();
    }
    let ok: Vec<_> = perms
        .into_iter()
        .filter(|(p, n, _)| !p.wide && p.m >= 256 && single_cycle(p, *n))
        .collect();
    let mut out = Vec::new();
    for g in groups(&ok) {
        let refs: Vec<&LabelledPerm> = g.iter().map(|(p, _, _)| p).collect();
        let wide = packed::splice(&refs);
        let n: usize = g.iter().map(|(_, n, _)| *n).sum();
        eprintln!(
            "unit: {} blocks, m {}, words {}",
            g.len(),
            wide.m,
            wide.lens.len()
        );
        let perm = packed::narrow(&wide).unwrap_or(wide);
        out.push(Unit {
            perm,
            n,
            want: String::new(),
        });
    }
    out
}

fn census(blocks: &[BlockCase]) {
    let perms = construct(blocks);
    println!("block\tn\tm\twords\tbits\tsingle\tv0\tv1\tv2\tv3\td1\td2\td3\tinl5_rows");
    let mut tot = [0usize; 5];
    for (i, (p, n, _)) in perms.iter().enumerate() {
        let mut pk = PackedPerm::default();
        packed::pack(p, &mut pk);
        let inl5 = pk
            .rec
            .iter()
            .filter(|r| (*r >> LEN_SHIFT) & 7 != packed::IND)
            .count();
        let mut v = [0usize; 4];
        let mut d = [0usize; 4];
        let mut buf = Vec::new();
        v[0] = packed::visits(&pk, *n);
        for r in 1..4 {
            d[r] = packed::double(&pk.rec, &mut buf);
            std::mem::swap(&mut pk.rec, &mut buf);
            v[r] = packed::visits(&pk, *n);
        }
        // distinct (code, successor code) pairs where both words are inline and the pair is
        // not split at an anchor: the dictionary a 4-byte pair-code format would need
        {
            let mut pairs = std::collections::HashSet::new();
            let anchors = packed::anchors_of(p.mark, p.m);
            for u in 0..p.m as usize {
                let (s1, c1) = p.next_and_code(u);
                let (_, c2) = p.next_and_code(s1 as usize);
                if !anchors.contains(&s1)
                    && p.lens[c1 as usize] != open2::LONG
                    && p.lens[c2 as usize] != open2::LONG
                {
                    pairs.insert((c1, c2));
                }
            }
            eprintln!(
                "pairs\t{}\t{}\t{}",
                blocks[i].index,
                p.lens.len(),
                pairs.len()
            );
        }
        tot[0] += n;
        for r in 0..4 {
            tot[r + 1] += v[r];
        }
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blocks[i].index,
            n,
            p.m,
            p.lens.len(),
            p.bits,
            single_cycle(p, *n),
            v[0],
            v[1],
            v[2],
            v[3],
            d[1],
            d[2],
            d[3],
            inl5
        );
    }
    eprintln!(
        "TOTAL n={} visits r0..r3={:?} bytes/visit r0..r3={:?}",
        tot[0],
        &tot[1..],
        tot[1..]
            .iter()
            .map(|&v| format!("{:.3}", tot[0] as f64 / v as f64))
            .collect::<Vec<_>>()
    );
    for l3 in [false, true] {
        let us = units(construct(blocks), l3);
        let narrow = us.iter().filter(|u| !u.perm.wide).count();
        let m: Vec<u32> = us.iter().map(|u| u.perm.m).collect();
        eprintln!(
            "units l3={l3}: {} units, {} narrow, m min {} max {}",
            us.len(),
            narrow,
            m.iter().min().unwrap(),
            m.iter().max().unwrap()
        );
    }
}

fn exact(blocks: &[BlockCase]) {
    let perms = construct(blocks);
    let mut arena = LanesArena::default();
    let mut pa = packed::Arena::default();
    let (mut out, mut o2) = (Vec::new(), Vec::new());
    let mut checks = 0;
    let mut lane_ok = [0usize; 4];
    for (p, n, want) in perms.iter() {
        let mut p = p.clone();
        walk_perm(&mut p, *n, &mut arena, &mut out);
        assert_eq!(&sha256_hex(&out), want, "ctrl4");
        let mut pk = PackedPerm::default();
        packed::pack(&p, &mut pk);
        let mut buf = Vec::new();
        for r in 0..4 {
            if r > 0 {
                packed::double(&pk.rec, &mut buf);
                std::mem::swap(&mut pk.rec, &mut buf);
            }
            lane_ok[r] += usize::from(packed::walk(&pk, *n, &mut pa, &mut o2));
            assert!(o2 == out, "packed round {r}");
            checks += 1;
        }
        {
            let mut sc = pairs::PairScratch::default();
            let mut q = LabelledPerm::default();
            pairs::pair_round(&p, &mut q, &mut sc);
            let mut q2 = LabelledPerm::default();
            pairs::pair_round(&q, &mut q2, &mut sc);
            walk_perm(&mut q, *n, &mut arena, &mut o2);
            assert!(o2 == out, "Q1");
            walk_perm(&mut q2, *n, &mut arena, &mut o2);
            assert!(o2 == out, "Q2");
            let mut ss = pairs::SlotScratch::default();
            let mut s1 = LabelledPerm::default();
            pairs::pair_round_slots(&p, &mut s1, &mut ss);
            let mut s2 = LabelledPerm::default();
            pairs::pair_round_slots(&s1, &mut s2, &mut ss);
            walk_perm(&mut s1, *n, &mut arena, &mut o2);
            assert!(o2 == out, "S1");
            walk_perm(&mut s2, *n, &mut arena, &mut o2);
            assert!(o2 == out, "S2");
            checks += 4;
        }
        let mut f = PackedPerm::default();
        packed::pack_double(&p, &mut f);
        for r in 1..3 {
            if r > 1 {
                packed::double(&f.rec, &mut buf);
                std::mem::swap(&mut f.rec, &mut buf);
            }
            packed::walk(&f, *n, &mut pa, &mut o2);
            assert!(o2 == out, "fused round {r}");
            checks += 1;
        }
    }
    eprintln!(
        "EXACT per-block: {} blocks, {checks} packed checks, lane walks taken r0..r3 {lane_ok:?}",
        perms.len()
    );
    for (name, range) in [("train", TRAIN), ("held", HELD)] {
        let sub = &blocks[range];
        let ps = construct(sub);
        let ok: Vec<_> = ps
            .iter()
            .filter(|(p, n, _)| !p.wide && p.m >= 256 && single_cycle(p, *n))
            .collect();
        let mut gi = 0;
        for g in groups(&ok) {
            let mut want = Vec::new();
            for (p, n, _) in g {
                let mut p = (*p).clone();
                walk_perm(&mut p, *n, &mut arena, &mut out);
                want.extend_from_slice(&out);
            }
            let refs: Vec<&LabelledPerm> = g.iter().map(|(p, _, _)| p).collect();
            let wide = packed::splice(&refs);
            let mut perm = packed::narrow(&wide).unwrap_or(wide);
            walk_perm(&mut perm, want.len(), &mut arena, &mut out);
            assert!(out == want, "spliced ctrl {name} {gi}");
            let mut pk = PackedPerm::default();
            packed::pack(&perm, &mut pk);
            let mut buf = Vec::new();
            for r in 0..3 {
                if r > 0 {
                    packed::double(&pk.rec, &mut buf);
                    std::mem::swap(&mut pk.rec, &mut buf);
                }
                packed::walk(&pk, want.len(), &mut pa, &mut o2);
                assert!(o2 == want, "spliced packed {name} {gi} r{r}");
            }
            {
                let mut sc = pairs::PairScratch::default();
                let mut q = LabelledPerm::default();
                pairs::pair_round(&perm, &mut q, &mut sc);
                let mut q2 = LabelledPerm::default();
                pairs::pair_round(&q, &mut q2, &mut sc);
                walk_perm(&mut q, want.len(), &mut arena, &mut o2);
                assert!(o2 == want, "spliced Q1 {name} {gi}");
                walk_perm(&mut q2, want.len(), &mut arena, &mut o2);
                assert!(o2 == want, "spliced Q2 {name} {gi}");
                let mut ss = pairs::SlotScratch::default();
                let mut s1 = LabelledPerm::default();
                pairs::pair_round_slots(&perm, &mut s1, &mut ss);
                let mut s2 = LabelledPerm::default();
                pairs::pair_round_slots(&s1, &mut s2, &mut ss);
                walk_perm(&mut s1, want.len(), &mut arena, &mut o2);
                assert!(o2 == want, "spliced S1 {name} {gi}");
                walk_perm(&mut s2, want.len(), &mut arena, &mut o2);
                assert!(o2 == want, "spliced S2 {name} {gi}");
            }
            let mut f = PackedPerm::default();
            packed::pack_double(&perm, &mut f);
            packed::walk(&f, want.len(), &mut pa, &mut o2);
            assert!(o2 == want, "spliced fused {name} {gi}");
            gi += 1;
        }
        eprintln!(
            "EXACT spliced {name}: {gi} groups below {MAX_ROWS} rows (from {} single-cycle blocks), ctrl fast {} fallback {}",
            ok.len(),
            open1::WALK_FAST.load(std::sync::atomic::Ordering::Relaxed),
            open1::WALK_FALLBACK.load(std::sync::atomic::Ordering::Relaxed)
        );
    }
}

const ARMS: [&str; 10] = [
    "ctrl4", "P0", "D1", "D2", "F1", "F2", "Q1", "Q2", "S1", "S2",
];
const NA: usize = ARMS.len();

/// One timed pass of `arm` over every unit: (pack ms, round ms, walk ms, visits)
#[derive(Default)]
struct QScratch {
    q: Vec<LabelledPerm>,
    tmp: LabelledPerm,
    sc: pairs::PairScratch,
    ss: pairs::SlotScratch,
}

#[allow(clippy::too_many_arguments)]
fn run_arm(
    qs: &mut QScratch,
    arm: usize,
    us: &mut [Unit],
    pks: &mut [PackedPerm],
    arena: &mut LanesArena,
    pa: &mut packed::Arena,
    out: &mut Vec<u8>,
    buf: &mut Vec<u64>,
) -> (f64, f64, f64) {
    let (mut tp, mut tr, mut tw) = (0f64, 0f64, 0f64);
    if qs.q.len() < us.len() {
        qs.q.resize_with(us.len(), LabelledPerm::default);
    }
    for (k, (u, pk)) in us.iter_mut().zip(pks.iter_mut()).enumerate() {
        if arm >= 8 {
            let t = Instant::now();
            pairs::pair_round_slots(&u.perm, &mut qs.q[k], &mut qs.ss);
            if arm == 9 {
                pairs::pair_round_slots(&qs.q[k], &mut qs.tmp, &mut qs.ss);
                std::mem::swap(&mut qs.q[k], &mut qs.tmp);
            }
            tr += t.elapsed().as_secs_f64();
            warm(&qs.q[k].edges);
            let t = Instant::now();
            walk_perm(&mut qs.q[k], u.n, arena, out);
            tw += t.elapsed().as_secs_f64();
        } else if arm >= 6 {
            let t = Instant::now();
            pairs::pair_round(&u.perm, &mut qs.q[k], &mut qs.sc);
            if arm == 7 {
                pairs::pair_round(&qs.q[k], &mut qs.tmp, &mut qs.sc);
                std::mem::swap(&mut qs.q[k], &mut qs.tmp);
            }
            tr += t.elapsed().as_secs_f64();
            warm(&qs.q[k].edges);
            let t = Instant::now();
            walk_perm(&mut qs.q[k], u.n, arena, out);
            tw += t.elapsed().as_secs_f64();
        } else if arm == 0 {
            warm(&u.perm.edges);
            let t = Instant::now();
            walk_perm(&mut u.perm, u.n, arena, out);
            tw += t.elapsed().as_secs_f64();
        } else if arm >= 4 {
            let t = Instant::now();
            packed::pack_double(&u.perm, pk);
            tp += t.elapsed().as_secs_f64();
            let t = Instant::now();
            for _ in 4..arm {
                packed::double(&pk.rec, buf);
                std::mem::swap(&mut pk.rec, buf);
            }
            tr += t.elapsed().as_secs_f64();
            warm(&pk.rec);
            let t = Instant::now();
            packed::walk(pk, u.n, pa, out);
            tw += t.elapsed().as_secs_f64();
        } else {
            let t = Instant::now();
            packed::pack(&u.perm, pk);
            tp += t.elapsed().as_secs_f64();
            let t = Instant::now();
            for _ in 1..arm {
                packed::double(&pk.rec, buf);
                std::mem::swap(&mut pk.rec, buf);
            }
            tr += t.elapsed().as_secs_f64();
            warm(&pk.rec);
            let t = Instant::now();
            packed::walk(pk, u.n, pa, out);
            tw += t.elapsed().as_secs_f64();
        }
        std::hint::black_box(&out);
    }
    (tp * 1e3, tr * 1e3, tw * 1e3)
}

/// Untimed read of a map's records before its timed walk, so every arm walks a map in the state
/// production leaves it, just written by its producer (amendment 3)
fn warm<T: Copy + Into<u64>>(xs: &[T]) {
    let mut acc = 0u64;
    for &x in xs {
        acc = acc.wrapping_add(x.into());
    }
    std::hint::black_box(acc);
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn bench(blocks: &[BlockCase], split: &str, l3: bool, rounds: usize) {
    let range = if split == "train" { TRAIN } else { HELD };
    let mut us = units(construct(&blocks[range]), l3);
    let rows: usize = us.iter().map(|u| u.perm.m as usize).sum();
    let bytes: usize = us.iter().map(|u| u.n).sum();
    let narrow = us.iter().filter(|u| !u.perm.wide).count();
    // visits per arm (untimed)
    let mut visits = [rows; NA];
    for (a, v) in visits.iter_mut().enumerate().skip(1) {
        *v = 0;
        for u in &us {
            let mut pk = PackedPerm::default();
            packed::pack(&u.perm, &mut pk);
            let mut buf = Vec::new();
            let r = if a >= 6 {
                0
            } else if a >= 4 {
                a - 3
            } else {
                a - 1
            };
            for _ in 0..r {
                packed::double(&pk.rec, &mut buf);
                std::mem::swap(&mut pk.rec, &mut buf);
            }
            *v += packed::visits(&pk, u.n);
        }
    }
    let mut pks: Vec<PackedPerm> = us.iter().map(|_| PackedPerm::default()).collect();
    let mut qs = QScratch::default();
    {
        let mut sc = pairs::PairScratch::default();
        let mut ss = pairs::SlotScratch::default();
        for a in 6..10 {
            visits[a] = 0;
            for u in &us {
                let mut q = LabelledPerm::default();
                if a >= 8 {
                    pairs::pair_round_slots(&u.perm, &mut q, &mut ss);
                } else {
                    pairs::pair_round(&u.perm, &mut q, &mut sc);
                }
                if a == 7 || a == 9 {
                    let mut q2 = LabelledPerm::default();
                    if a == 9 {
                        pairs::pair_round_slots(&q, &mut q2, &mut ss);
                    } else {
                        pairs::pair_round(&q, &mut q2, &mut sc);
                    }
                    q = q2;
                }
                let mut pk = PackedPerm::default();
                packed::pack(&q, &mut pk);
                visits[a] += packed::visits(&pk, u.n);
            }
        }
    }
    let mut arena = LanesArena::default();
    let mut pa = packed::Arena::default();
    let mut out = Vec::new();
    let mut buf = Vec::new();
    // warm-up
    for a in 0..NA {
        run_arm(
            &mut qs, a, &mut us, &mut pks, &mut arena, &mut pa, &mut out, &mut buf,
        );
    }
    let mut samples: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new(); NA];
    for r in 0..rounds {
        for k in 0..NA {
            let a = (r + k) % NA;
            let s = run_arm(
                &mut qs, a, &mut us, &mut pks, &mut arena, &mut pa, &mut out, &mut buf,
            );
            samples[a].push(s);
        }
    }
    let mut ctrl: Vec<f64> = samples[0].iter().map(|s| s.2).collect();
    let spread =
        ctrl.iter().cloned().fold(0f64, f64::max) / ctrl.iter().cloned().fold(f64::MAX, f64::min);
    let c = median(&mut ctrl);
    println!(
        "# split={split} regime={} units={} narrow={narrow} rows={rows} bytes={bytes} rounds={rounds} ctrl_spread={spread:.4} {}",
        if l3 { "L3" } else { "L2" },
        us.len(),
        if spread <= 1.25 { "VALID" } else { "VOID" }
    );
    println!("arm\tvisits\tB/visit\tpack_ms\tround_ms\twalk_ms\tpaid_ms\toracle/ctrl\tpaid/ctrl\twalk_ns/visit\tround_ns/row\tpaid_min\tpaid_max");
    for a in 0..NA {
        let mut p: Vec<f64> = samples[a].iter().map(|s| s.0).collect();
        let mut rr: Vec<f64> = samples[a].iter().map(|s| s.1).collect();
        let mut w: Vec<f64> = samples[a].iter().map(|s| s.2).collect();
        let mut tot: Vec<f64> = samples[a].iter().map(|s| s.0 + s.1 + s.2).collect();
        let (pm, rm, wm) = (median(&mut p), median(&mut rr), median(&mut w));
        let tm = median(&mut tot);
        let rounds_n = match a {
            6 | 8 => 1,
            7 | 9 => 2,
            4 | 5 => a - 4,
            _ => a.saturating_sub(1),
        };
        println!(
            "{}\t{}\t{:.3}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.3}\t{}\t{:.2}\t{:.2}",
            ARMS[a],
            visits[a],
            bytes as f64 / visits[a] as f64,
            pm,
            rm,
            wm,
            tm,
            wm / c,
            tm / c,
            wm * 1e6 / visits[a] as f64,
            if rounds_n > 0 {
                format!("{:.3}", rm * 1e6 / (rows * rounds_n) as f64)
            } else {
                "-".into()
            },
            tot[0],
            tot[tot.len() - 1]
        );
    }
    for (a, s) in samples.iter().enumerate() {
        let row: Vec<String> = s
            .iter()
            .map(|x| format!("{:.3}", x.0 + x.1 + x.2))
            .collect();
        println!("raw\t{}\t{}", ARMS[a], row.join(","));
    }
    let _ = LINK;
}

/// Development diagnostic: the cost floor of a round's memory pattern on this machine
fn floor(blocks: &[BlockCase]) {
    let us = units(construct(blocks), false);
    let rows: usize = us.iter().map(|u| u.perm.m as usize).sum();
    let mut dst: Vec<u32> = Vec::new();
    let mut ss = pairs::SlotScratch::default();
    let mut sc = pairs::PairScratch::default();
    let mut q = LabelledPerm::default();
    let mut res: Vec<Vec<f64>> = vec![Vec::new(); 6];
    let mut g: Vec<u32> = Vec::new();
    for _ in 0..7 {
        for k in 0..6 {
            let t = Instant::now();
            for u in &us {
                let e = &u.perm.edges[..u.perm.m as usize];
                let mask = (1u32 << u.perm.bits) - 1;
                match k {
                    0 => {
                        dst.clear();
                        dst.extend_from_slice(e);
                    }
                    1 => {
                        dst.clear();
                        dst.extend(e.iter().map(|&x| e[(x & mask) as usize]));
                    }
                    2 => {
                        pairs::pair_round(&u.perm, &mut q, &mut sc);
                    }
                    4 | 5 => {
                        // the round's arithmetic without the interning table
                        let bits = u.perm.bits;
                        let lens = &u.perm.lens;
                        g.clear();
                        g.extend(e.iter().map(|&x| e[(x & mask) as usize]));
                        dst.clear();
                        for (&x, &xs) in e.iter().zip(g.iter()) {
                            let (c1, c2) = (x >> bits, xs >> bits);
                            let (l1, l2) = (lens[c1 as usize], lens[c2 as usize]);
                            let ok = (l1 != 255)
                                & (l2 != 255)
                                & (usize::from(l1) + usize::from(l2) <= 16);
                            let code = if k == 5 {
                                (c1 ^ (c2 << 3)) & 0x3FFF
                            } else {
                                c2
                            };
                            let sel = 0u32.wrapping_sub(u32::from(ok));
                            let paired = (xs & mask) | (code << bits);
                            dst.push(x ^ ((x ^ paired) & sel));
                        }
                    }
                    _ => {
                        pairs::pair_round_slots(&u.perm, &mut q, &mut ss);
                    }
                }
                std::hint::black_box(&dst);
            }
            res[k].push(t.elapsed().as_secs_f64() * 1e9 / rows as f64);
        }
    }
    for (k, name) in [
        "copy",
        "gather",
        "pair_hash",
        "pair_slots",
        "arith_only",
        "arith_mix",
    ]
    .iter()
    .enumerate()
    {
        println!("{name}\t{:.3} ns/row", median(&mut res[k]));
    }
}

/// Piece census (exploratory): maximal row ranges on which J is affine (+1) with one code, and
/// on which the Q1 doubled map (J o J with a pair code, or J kept) is affine with one key.
fn pieces(blocks: &[BlockCase]) {
    let perms = construct(blocks);
    println!("block\tm\tpj_aff\tpj\tpq\tdoubled\tw1\tw2\tw3_4\tw5_8\tw9p\tq1\tq2\tq3_4\tq5_8\tq9p");
    let mut t = [0usize; 15];
    for (i, (p, _n, _)) in perms.iter().enumerate() {
        let m = p.m as usize;
        let anchors = packed::anchors_of(p.mark, p.m);
        let mut anc = vec![false; m];
        for a in anchors {
            anc[a as usize] = true;
        }
        // per-row Q1 decision: (target, key)
        let mut tgt = vec![0u32; m];
        let mut key = vec![0u64; m];
        let mut doubled = 0usize;
        for u in 0..m {
            let (s1, c1) = p.next_and_code(u);
            let (s2, c2) = p.next_and_code(s1 as usize);
            let (l1, l2) = (p.lens[c1 as usize], p.lens[c2 as usize]);
            let ok = l1 != open2::LONG
                && l2 != open2::LONG
                && usize::from(l1) + usize::from(l2) <= open2::INLINE
                && !anc[s1 as usize];
            if ok {
                tgt[u] = s2;
                key[u] = (1u64 << 63) | (u64::from(c1) << 32) | u64::from(c2);
                doubled += 1;
            } else {
                tgt[u] = s1;
                key[u] = u64::from(c1);
            }
        }
        let (mut pja, mut pj, mut pq) = (1usize, 1usize, 1usize);
        let mut wj = [0usize; 5];
        let mut wq = [0usize; 5];
        let bucket = |w: usize| match w {
            1 => 0,
            2 => 1,
            3..=4 => 2,
            5..=8 => 3,
            _ => 4,
        };
        let (mut runj, mut runq) = (1usize, 1usize);
        for u in 1..m {
            let (a0, c0) = p.next_and_code(u - 1);
            let (a1, c1) = p.next_and_code(u);
            let aff = a1 == a0.wrapping_add(1);
            if !aff {
                pja += 1;
            }
            if aff && c0 == c1 {
                runj += 1;
            } else {
                pj += 1;
                wj[bucket(runj)] += runj;
                runj = 1;
            }
            if tgt[u] == tgt[u - 1].wrapping_add(1) && key[u] == key[u - 1] {
                runq += 1;
            } else {
                pq += 1;
                wq[bucket(runq)] += runq;
                runq = 1;
            }
        }
        wj[bucket(runj)] += runj;
        wq[bucket(runq)] += runq;
        let row = [
            m, pja, pj, pq, doubled, wj[0], wj[1], wj[2], wj[3], wj[4], wq[0], wq[1], wq[2], wq[3],
            wq[4],
        ];
        for k in 0..15 {
            t[k] += row[k];
        }
        println!(
            "{}\t{}",
            blocks[i].index,
            row.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join("\t")
        );
    }
    println!(
        "total\t{}",
        t.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("\t")
    );
    let m = t[0] as f64;
    eprintln!(
        "rows/piece: J-affine {:.2}, J {:.2}, Q1 {:.2}; doubled {:.3}",
        m / t[1] as f64,
        m / t[2] as f64,
        m / t[3] as f64,
        t[4] as f64 / m
    );
}

/// Retained rows in rank order (Open's rank assignment: row order), each with its L byte and
/// whether it is residual (a thin run of width 1, or the marked singleton split from a thick run)
fn retained(records: &[u16], p: u32, limit: u32) -> (Vec<u8>, Vec<bool>) {
    let (mut byte, mut res) = (Vec::new(), Vec::new());
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < records.len() {
        let c = (records[i] >> 8) as u8;
        let mut w = u32::from(records[i] & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        let end = pos + w;
        if w > limit {
            if pos <= p && p < end {
                byte.push(c);
                res.push(true);
            }
        } else {
            for _ in 0..w {
                byte.push(c);
                res.push(w == 1);
            }
        }
        pos = end;
    }
    (byte, res)
}

/// Byte-stretch bound: in any first-return map of LF onto a retained set `S`, a piece that is
/// affine with one code holds one word, so one L byte; rank-adjacent rows of `S` with different
/// L bytes lie in different pieces. Counts maximal same-byte stretches of `R` and of the
/// residual in their own rank orders, checks the premise against Open's actual `J`, and reports
/// the residual rows per piece that the actual `J` realises.
fn bound(blocks: &[BlockCase]) {
    let perms = construct(blocks);
    println!("block\tm\tres\tstr_r\tstr_res\tpj\tpj_res\tres_in_pj_res\tviol\tfirst_eq\tlast_eq\tres_w6p");
    let mut t = [0usize; 11];
    for (i, (p, _n, _)) in perms.iter().enumerate() {
        let b = &blocks[i];
        let (byte, res) = retained(b.runs.records(), b.orig_ptr, LIMIT);
        let m = p.m as usize;
        assert_eq!(byte.len(), m, "retained count, block {}", b.index);
        let nres = res.iter().filter(|&&r| r).count();
        let mut str_r = 0usize;
        for u in 0..m {
            if u == 0 || byte[u] != byte[u - 1] {
                str_r += 1;
            }
        }
        let mut str_res = 0usize;
        let mut prev: Option<u8> = None;
        for u in 0..m {
            if res[u] {
                if prev != Some(byte[u]) {
                    str_res += 1;
                }
                prev = Some(byte[u]);
            }
        }
        // The walk runs d -> s = next(d) with d's code; s is a retained row and the word of d
        // ends with L[s] (checked here), so a one-code piece maps onto rows of one L byte.
        let (mut first_eq, mut last_eq) = (0usize, 0usize);
        for d in 0..m {
            let (s, c) = p.next_and_code(d);
            let w = open2::word_slice(c as usize, &p.inline16, &p.lens, &p.spelling);
            if w.first() == Some(&byte[s as usize]) {
                first_eq += 1;
            }
            if w.last() == Some(&byte[s as usize]) {
                last_eq += 1;
            }
        }
        // actual pieces (affine +1, one code) in d; each piece's image [s0, s0+w) is counted for
        // residual rows; `viol` counts pieces whose image crosses an L-byte change (must be 0)
        let (mut pj, mut pj_res, mut res_in, mut viol, mut res_w6) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut close = |d0: usize, d1: usize| {
            pj += 1;
            let s0 = p.next_and_code(d0).0 as usize;
            let w = d1 - d0;
            let img = s0..s0 + w;
            if byte[img.clone()].iter().any(|&x| x != byte[s0]) {
                viol += 1;
            }
            let r = res[img].iter().filter(|&&x| x).count();
            if r > 0 {
                pj_res += 1;
                res_in += r;
                if w >= 6 {
                    res_w6 += r;
                }
            }
        };
        let mut start = 0usize;
        for u in 1..m {
            let (a0, c0) = p.next_and_code(u - 1);
            let (a1, c1) = p.next_and_code(u);
            if !(a1 == a0.wrapping_add(1) && c0 == c1) {
                close(start, u);
                start = u;
            }
        }
        close(start, m);
        assert_eq!(res_in, nres);
        let row = [m, nres, str_r, str_res, pj, pj_res, res_in, viol, first_eq, last_eq, res_w6];
        for k in 0..11 {
            t[k] += row[k];
        }
        println!(
            "{}\t{}",
            b.index,
            row.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t")
        );
    }
    println!(
        "total\t{}",
        t.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t")
    );
    let f = |a: usize, b: usize| a as f64 / b as f64;
    eprintln!(
        "m {} res {}; bound rows/piece: R {:.3}, residual {:.3}; actual J rows/piece {:.3}, residual rows per J piece holding residual {:.3}; residual rows in J pieces >= 6 wide {:.4}; premise violations {}; word first byte = L {:.4}, last byte = L {:.4}",
        t[0], t[1], f(t[0], t[2]), f(t[1], t[3]), f(t[0], t[4]), f(t[6], t[5]), f(t[10], t[1]), t[7], f(t[8], t[0]), f(t[9], t[0])
    );
}

/// Outside the frozen rule: pieces of Open's actual map when the key drops the word's final byte
/// (which equals `L[next]` and could be read from the L column instead): affine `+1` with the same
/// word prefix and length. Reports rows per piece overall and residual image rows per piece.
fn prefix_pieces(blocks: &[BlockCase]) {
    let perms = construct(blocks);
    let (mut m_t, mut pieces, mut res_t, mut pres) = (0usize, 0usize, 0usize, 0usize);
    for (i, (p, _n, _)) in perms.iter().enumerate() {
        let b = &blocks[i];
        let (_byte, res) = retained(b.runs.records(), b.orig_ptr, LIMIT);
        let m = p.m as usize;
        let key = |d: usize| {
            let (s, c) = p.next_and_code(d);
            let w = open2::word_slice(c as usize, &p.inline16, &p.lens, &p.spelling);
            (s, &w[..w.len() - 1])
        };
        let mut close = |d0: usize, d1: usize| {
            pieces += 1;
            let s0 = p.next_and_code(d0).0 as usize;
            if res[s0..s0 + (d1 - d0)].iter().any(|&x| x) {
                pres += 1;
            }
        };
        let mut start = 0usize;
        for u in 1..m {
            let (a0, w0) = key(u - 1);
            let (a1, w1) = key(u);
            if !(a1 == a0.wrapping_add(1) && w0 == w1) {
                close(start, u);
                start = u;
            }
        }
        close(start, m);
        m_t += m;
        res_t += res.iter().filter(|&&x| x).count();
    }
    eprintln!(
        "prefix-keyed pieces: rows/piece {:.3}; residual rows per piece meeting residual {:.3}",
        m_t as f64 / pieces as f64,
        res_t as f64 / pres as f64
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let windows = PathBuf::from(&args[2]);
    let cache = PathBuf::from(&args[3]);
    let bz2 = load_or_build_wikidata_bz2(&windows, &cache);
    let all = extract_blocks(&bz2);
    let open: Vec<BlockCase> = all.into_iter().filter(|b| b.open_admitted).collect();
    assert_eq!(open.len(), 233, "Open-admitted blocks");
    match args[1].as_str() {
        "census" => census(&open[TRAIN]),
        "pieces" => pieces(&open[TRAIN]),
        "pieces-held" => pieces(&open[HELD]),
        "census-held" => census(&open[HELD]),
        "bound" => bound(&open[TRAIN]),
        "bound-held" => bound(&open[HELD]),
        "prefix" => prefix_pieces(&open[TRAIN]),
        "prefix-held" => prefix_pieces(&open[HELD]),
        "exact" => exact(&open),
        "floor" => floor(&open[TRAIN]),
        "bench" => {
            let split = args[4].as_str();
            let l3 = args[5] == "l3";
            let rounds: usize = args.get(6).map(|s| s.parse().unwrap()).unwrap_or(9);
            bench(&open, split, l3, rounds)
        }
        m => panic!("unknown mode {m}"),
    }
}
