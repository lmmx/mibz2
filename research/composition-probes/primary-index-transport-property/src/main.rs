//! Runs the five frozen suites of PROTOCOL.md and prints counts as TSV-friendly lines.
use primary_index_transport_property::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, k: usize) -> usize {
        (self.next() % k as u64) as usize
    }
}

#[derive(Default)]
struct Tally {
    blocks: usize,
    derived: usize,
    cases: BTreeMap<String, usize>,
    oracle_ok: usize,
    oracle_err: usize,
    partial_lap: usize,
    ours_disagree: Vec<String>,
    mismatches: Vec<String>,
}

impl Tally {
    fn add(&mut self, o: Tally) {
        self.blocks += o.blocks;
        self.derived += o.derived;
        for (k, v) in o.cases {
            *self.cases.entry(k).or_default() += v;
        }
        self.oracle_ok += o.oracle_ok;
        self.oracle_err += o.oracle_err;
        self.partial_lap += o.partial_lap;
        self.ours_disagree.extend(o.ours_disagree);
        self.mismatches.extend(o.mismatches);
    }
    fn print(&self, name: &str) {
        println!(
            "{name}\tblocks={}\tderived_decodes={}\toracle_ok={}\toracle_err={}\tpartial_lap={}\tcases={:?}\tmismatches={}\tshipped_disagree={}",
            self.blocks,
            self.derived,
            self.oracle_ok,
            self.oracle_err,
            self.partial_lap,
            self.cases,
            self.mismatches.len(),
            self.ours_disagree.len()
        );
        for m in self.mismatches.iter().take(10) {
            println!("  {m}");
        }
        for m in self.ours_disagree.iter().take(10) {
            println!("  shipped: {m}");
        }
    }
}

/// the cycle length of row r under the column's LF
fn cycle_len(l: &[u8], r: usize) -> usize {
    let col = Column::new(l);
    let mut s = col.lf[r];
    let mut k = 1;
    while s != r {
        s = col.lf[s];
        k += 1;
    }
    k
}

fn one(spec: &Spec, contexts: &[Vec<u8>], t: &mut Tally) {
    t.blocks += 1;
    let stream = craft(std::slice::from_ref(spec));
    match check_block(&Reference, spec, contexts) {
        Ok((want, cases)) => {
            t.derived += cases.len();
            for c in cases {
                *t.cases.entry(format!("{c:?}")).or_default() += 1;
            }
            match &want {
                Ok(_) => t.oracle_ok += 1,
                Err(_) => t.oracle_err += 1,
            }
            if (spec.orig_ptr as usize) < spec.ll.len()
                && spec.ll.len() % cycle_len(&spec.ll, spec.orig_ptr as usize) != 0
            {
                t.partial_lap += 1;
            }
            let ours = mibz2::decode(&stream);
            let agree = match (&want, &ours) {
                (Ok(a), Ok(b)) => a == b,
                (Err(_), Err(_)) => true,
                _ => false,
            };
            if !agree {
                t.ours_disagree.push(format!(
                    "column {:?} origPtr {}: libbzip2 {:?} shipped {:?}",
                    String::from_utf8_lossy(&spec.ll),
                    spec.orig_ptr,
                    want.as_ref().map(|v| v.len()),
                    ours.as_ref().map(|v| v.len())
                ));
            }
        }
        Err(m) => t.mismatches.push(m),
    }
}

fn all_words(alpha: &[u8], max: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut layer: Vec<Vec<u8>> = vec![vec![]];
    for _ in 0..max {
        let mut next = Vec::new();
        for w in &layer {
            for &a in alpha {
                let mut x = w.clone();
                x.push(a);
                next.push(x);
            }
        }
        out.extend(next.iter().cloned());
        layer = next;
    }
    out
}

fn par<T: Send + Sync>(items: &[T], f: impl Fn(&T, &mut Tally) + Sync) -> Tally {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let next = AtomicUsize::new(0);
    let total = Mutex::new(Tally::default());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut t = Tally::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    f(&items[i], &mut t);
                }
                total.lock().unwrap().add(t);
            });
        }
    });
    total.into_inner().unwrap()
}

fn suite1() -> Tally {
    let mut cols = Vec::new();
    for (alpha, max) in [(&b"ab"[..], 10), (&b"abc"[..], 7)] {
        for l in all_words(alpha, max) {
            cols.push((l, all_words(alpha, 3)));
        }
    }
    par(&cols, |(l, ctx), t| {
        for p in 0..l.len() {
            one(&Spec::of(l.clone(), p as u32), ctx, t);
        }
    })
}

fn suite2() -> Tally {
    let mut cols = Vec::new();
    for (alpha, max) in [(&b"ab"[..], 6), (&b"abc"[..], 6)] {
        for l in all_words(alpha, max) {
            cols.push((l, all_words(alpha, 3)));
        }
    }
    par(&cols, |(l, ctx), t| {
        let n = l.len() as u32;
        for p in [n, n + 7] {
            one(&Spec::of(l.clone(), p), ctx, t);
        }
        for p in 0..n {
            let mut s = Spec::of(l.clone(), p);
            s.crc ^= 1 << (p % 32);
            one(&s, ctx, t);
        }
    })
}

fn random_column(rng: &mut Rng) -> Vec<u8> {
    let n = 2 + rng.below(4095);
    let sigma = 2 + rng.below(255);
    let skew = rng.below(3);
    let base = rng.below(256 - sigma + 1) as u8;
    (0..n)
        .map(|_| {
            let x = match skew {
                0 => rng.below(sigma),
                1 => rng.below(sigma).min(rng.below(sigma)),
                _ => rng.below(sigma).min(rng.below(sigma)).min(rng.below(4)),
            };
            base + x as u8
        })
        .collect()
}

fn random_contexts(l: &[u8], p: usize, rng: &mut Rng) -> Vec<Vec<u8>> {
    let col = Column::new(l);
    let mut ctx: Vec<Vec<u8>> = (0..=255u8)
        .filter(|&c| l.contains(&c))
        .map(|c| vec![c])
        .collect();
    for _ in 0..10 {
        let r = rng.below(l.len());
        let k = 2 + rng.below(7);
        ctx.push(col.spell(r, k));
    }
    if p < l.len() {
        for k in 1..=6 {
            ctx.push(col.spell(p, k));
        }
    }
    ctx
}

fn suite3() -> Tally {
    let seeds: Vec<u64> = (0..400).collect();
    par(&seeds, |&s, t| {
        let mut rng = Rng(0x5eed_0003 ^ s << 20);
        let l = random_column(&mut rng);
        for _ in 0..5 {
            let p = rng.below(l.len());
            let ctx = random_contexts(&l, p, &mut rng);
            one(&Spec::of(l.clone(), p as u32), &ctx, t);
        }
    })
}

fn has_run4(b: &[u8]) -> bool {
    b.windows(4).any(|w| w.iter().all(|&x| x == w[0]))
}

fn real_block(input: &[u8], ctx_len: usize, rng: Option<&mut Rng>, t: &mut Tally, copies: &Mutex<BTreeMap<(usize, usize), usize>>) {
    let stream = compress(input);
    let p = first_orig_ptr(&stream) as usize;
    let block = rle1(input);
    let (l, sa) = sorted_rotations(&block);
    let n = block.len();
    // row p must equal rotation 0, whichever copy the encoder named
    let rot = |i: usize| -> Vec<u8> { (0..n).map(|k| block[(i + k) % n]).collect() };
    let r0 = rot(0);
    let equal: Vec<usize> = (0..n).filter(|&r| rot(sa[r]) == r0).collect();
    if !equal.contains(&p) {
        t.mismatches.push(format!("encoder origPtr {p} is not rotation 0 for {:?}", String::from_utf8_lossy(input)));
        return;
    }
    if equal.len() > 1 {
        let idx = equal.iter().position(|&r| r == p).unwrap();
        *copies.lock().unwrap().entry((idx, equal.len())).or_default() += 1;
    }
    let want = oracle(&stream);
    if want.as_deref() != Ok(input) {
        t.mismatches.push("libbzip2 does not round-trip".into());
        return;
    }
    let spec = Spec::of(l.clone(), p as u32);
    // the crafted column stream must agree with the real one
    if oracle(&craft(std::slice::from_ref(&spec))).as_deref() != Ok(input) {
        t.mismatches.push(format!("sorted-rotation column differs from encoder's for {:?}", String::from_utf8_lossy(input)));
        return;
    }
    let col = Column::new(&l);
    let ctx: Vec<Vec<u8>> = match rng {
        None => {
            let mut alpha: Vec<u8> = block.clone();
            alpha.sort_unstable();
            alpha.dedup();
            all_words(&alpha, ctx_len)
        }
        Some(rng) => {
            let mut v: Vec<Vec<u8>> = (0..24).map(|_| col.spell(rng.below(n), 1 + rng.below(ctx_len))).collect();
            v.extend((1..=ctx_len).map(|k| col.spell(p, k)));
            v
        }
    };
    one(&spec, &ctx, t);
}

fn suite4() -> (Tally, BTreeMap<(usize, usize), usize>) {
    let copies = Mutex::new(BTreeMap::new());
    let inputs: Vec<Vec<u8>> = all_words(b"ab", 14).into_iter().filter(|b| !has_run4(b)).collect();
    let mut t = par(&inputs, |b, t| real_block(b, 3, None, t, &copies));
    let texts: Vec<&[u8]> = vec![
        include_bytes!("../../../../src/bwt.rs"),
        include_bytes!("../../../../src/rle.rs"),
        include_bytes!("../../../../src/mtf.rs"),
        include_bytes!("../../../../README.md"),
        include_bytes!("../PROTOCOL.md"),
    ];
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut rng = Rng(0x5eed_0004);
    for i in 0..12 {
        let len = 1024 * (1 + rng.below(64));
        let b: Vec<u8> = match i % 4 {
            3 => {
                // periodic block: a text fragment repeated
                let src = texts[i % texts.len()];
                let k = 1 + rng.below(200.min(src.len()));
                let start = rng.below(src.len() - k + 1);
                src[start..start + k].iter().copied().cycle().take(len.max(k * 2) / k * k).collect()
            }
            _ => {
                let src = texts[i % texts.len()];
                let len = len.min(src.len());
                let start = rng.below(src.len() - len + 1);
                src[start..start + len].to_vec()
            }
        };
        blocks.push(b);
    }
    let rngs = Mutex::new(Rng(0x5eed_0044));
    let t2 = par(&blocks, |b, t| {
        let mut r = Rng(rngs.lock().unwrap().next());
        real_block(b, 4, Some(&mut r), t, &copies);
    });
    t.add(t2);
    (t, copies.into_inner().unwrap())
}

fn suite5() -> Tally {
    let seeds: Vec<u64> = (0..50).collect();
    par(&seeds, |&s, t| {
        let mut rng = Rng(0x5eed_0005 ^ s << 20);
        let k = 2 + rng.below(4);
        let mut specs = Vec::new();
        let mut ctxs = Vec::new();
        for _ in 0..k {
            let l = if rng.below(2) == 0 {
                let alpha: &[u8] = if rng.below(2) == 0 { b"ab" } else { b"abc" };
                let n = 1 + rng.below(9);
                (0..n).map(|_| alpha[rng.below(alpha.len())]).collect()
            } else {
                random_column(&mut rng)
            };
            let p = rng.below(l.len());
            let ctx = random_contexts(&l, p, &mut rng);
            let w = ctx[rng.below(ctx.len())].clone();
            specs.push(Spec::of(l, p as u32));
            ctxs.push(w);
        }
        t.blocks += 1;
        let stream = craft(&specs);
        let want = oracle(&stream);
        let mut got: Result<Vec<u8>, &str> = Ok(Vec::new());
        for (spec, w) in specs.iter().zip(&ctxs) {
            let col = Column::new(&spec.ll);
            let r = match derive(&col, spec.orig_ptr as usize, w) {
                Ok(d) => {
                    t.derived += 1;
                    *t.cases.entry(format!("{:?}", d.case)).or_default() += 1;
                    derived_block_output(&Reference, &d.block, spec.crc)
                }
                Err(e) => panic!("{e:?}"),
            };
            got = match (got, r) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Err(e), _) | (_, Err(e)) => Err(e),
            };
        }
        match &want {
            Ok(_) => t.oracle_ok += 1,
            Err(_) => t.oracle_err += 1,
        }
        let ok = match (&want, &got) {
            (Ok(a), Ok(b)) => a == b,
            (Err(_), Err(_)) => true,
            _ => false,
        };
        if !ok {
            t.mismatches.push(format!("multi-block seed {s}: libbzip2 {:?} derived {:?}", want.as_ref().map(|v| v.len()), got.as_ref().map(|v| v.len())));
        }
        let ours = mibz2::decode(&stream);
        if !matches!((&want, &ours), (Ok(a), Ok(b)) if a == b) && !(want.is_err() && ours.is_err()) {
            t.ours_disagree.push(format!("multi-block seed {s}"));
        }
    })
}

/// Deliberately wrong derived decoders: the gate must reject each one
struct IgnoreDelta;
impl DerivedWalk for IgnoreDelta {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError> {
        Reference.walk(&DerivedBlock { delta: 0, ..b.clone() })
    }
}
struct IgnoreException;
impl DerivedWalk for IgnoreException {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError> {
        Reference.walk(&DerivedBlock { exception: None, ..b.clone() })
    }
}
struct UnstableTies;
impl DerivedWalk for UnstableTies {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError> {
        // reverse the order of rows that share a code: a tie rule a decoder must not change
        let mut by: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (k, &c) in b.codes.iter().enumerate() {
            by.entry(c).or_default().push(k);
        }
        let mut perm: Vec<usize> = (0..b.codes.len()).collect();
        for v in by.values() {
            for (i, &k) in v.iter().enumerate() {
                perm[k] = v[v.len() - 1 - i];
            }
        }
        Reference.walk(&DerivedBlock { pi: perm[b.pi.min(perm.len().saturating_sub(1))], ..b.clone() })
    }
}
struct WholeLaps;
impl DerivedWalk for WholeLaps {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError> {
        // assume the walk closes: spell one derived cycle and rotate it by delta
        let mut v = Reference.walk(&DerivedBlock { delta: 0, n: b.n, ..b.clone() })?;
        let d = b.delta % v.len().max(1);
        v.rotate_left(d);
        Ok(v)
    }
}

fn mutants() -> bool {
    let cols: Vec<Vec<u8>> = all_words(b"abc", 6);
    let ctx = all_words(b"abc", 2);
    let mut all = true;
    fn hits<D: DerivedWalk>(d: &D, cols: &[Vec<u8>], ctx: &[Vec<u8>]) -> usize {
        let mut k = 0;
        for l in cols {
            for p in 0..l.len() {
                if check_block(d, &Spec::of(l.clone(), p as u32), ctx).is_err() {
                    k += 1;
                }
            }
        }
        k
    }
    for (name, k) in [
        ("reference", hits(&Reference, &cols, &ctx)),
        ("ignore_delta", hits(&IgnoreDelta, &cols, &ctx)),
        ("ignore_exception", hits(&IgnoreException, &cols, &ctx)),
        ("unstable_ties", hits(&UnstableTies, &cols, &ctx)),
        ("whole_laps", hits(&WholeLaps, &cols, &ctx)),
    ] {
        println!("mutant\t{name}\tblocks_rejected={k}");
        all &= (name == "reference") == (k == 0);
    }
    all
}

fn main() {
    let which: Vec<String> = std::env::args().skip(1).collect();
    let run = |s: &str| which.is_empty() || which.iter().any(|w| w == s);
    let start = std::time::Instant::now();
    let mut total = Tally::default();
    if run("1") {
        let t = suite1();
        t.print("suite1_exhaustive_columns");
        total.add(t);
    }
    if run("2") {
        let t = suite2();
        t.print("suite2_malformed_headers");
        total.add(t);
    }
    if run("3") {
        let t = suite3();
        t.print("suite3_random_wide_columns");
        total.add(t);
    }
    if run("4") {
        let (t, copies) = suite4();
        t.print("suite4_real_encoder");
        println!("suite4_periodic_copy_choice\t(copy index, copies) -> count\t{copies:?}");
        total.add(t);
    }
    if run("5") {
        let t = suite5();
        t.print("suite5_multi_block");
        total.add(t);
    }
    if run("mutants") && !mutants() {
        total.mismatches.push("a mutant passed the gate or the reference failed".into());
    }
    total.print("TOTAL");
    println!("elapsed_s\t{:.1}", start.elapsed().as_secs_f64());
    let verdict = if total.mismatches.is_empty() { "PASS" } else { "SCOPED FAILURE" };
    println!("verdict\t{verdict}");
    if !total.mismatches.is_empty() {
        std::process::exit(1);
    }
}
