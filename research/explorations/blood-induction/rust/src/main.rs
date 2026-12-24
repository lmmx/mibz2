//! `induct verify|time|run|fuzz|census ...`: mibz2 v0.5.35's own constructor and elimination
//! against the Blood ones, in one process, on the same buffers and the same captured blocks.
mod owned;
use owned::{Arena, Node, Tape};
use std::time::Instant;

extern "C" {
    fn mibz2_construct(ns: usize, n: u32, m: u32, thin: *const u32, thick: *const u32, strips: *const u32,
        image: *mut u32, a: *mut u32, alen: usize, v: *mut u8, vlen: usize, out: *mut [u32; 3]);
    fn mibz2_eliminate(kernel: u32, a: *mut u32, alen: usize, v: *mut u8, vlen: usize, limit: usize,
        nodes: u32, rows: u32, bottom: u32, out: *mut [u32; 4]);
    fn mibz2_state_hash(a: *mut u32, alen: usize, v: *mut u8, vlen: usize, limit: usize, stop: usize) -> u64;
    fn bl_construct(rows: u32, kept: u32, thin: *const u32, thin_len: usize, thick: *const u32, thick_len: usize,
        strips: *const u32, strips_len: usize, image: *mut u32, image_len: usize, a: *mut Arena,
        v: *mut u8, vlen: usize, out: *mut [u32; 3]);
    fn bl_induce(arm: u32, a: *mut Arena, v: *mut u8, vlen: usize, limit: u32, rows: u32, out: *mut [u32; 4]);
    fn bl_induce_sized(arm: u32, a: *mut Arena, v: *mut [u8; 524320], limit: u32, rows: u32, out: *mut [u32; 4]);
    fn blood_last_trap_code() -> i32;
}
// (the rlib that defines the `mibz2_*` symbols)
use mibz2 as _;

#[derive(Clone)]
struct Case {
    n: u32,
    m: u32,
    nodes: u32,
    widest: u32,
    steps: u32,
    stop: u32,
    vlen: usize,
    limit: u32,
    hash: u64,
    thin: Vec<u32>,
    thick: Vec<u32>,
    strips: Vec<u32>,
}

fn load(path: &str) -> Vec<Case> {
    let bytes = std::fs::read(path).unwrap();
    let w: Vec<u32> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    let (mut i, mut out) = (0, Vec::new());
    while i < w.len() {
        let h = &w[i..i + 12];
        assert_eq!(h[0], 0xB100_D001);
        let s = i + 12 + 512;
        let e = s + 3 * h[1] as usize;
        out.push(Case {
            n: h[2], m: h[3], nodes: h[4], widest: h[5], steps: h[6], stop: h[7],
            vlen: h[8] as usize, limit: h[9], hash: u64::from(h[10]) | u64::from(h[11]) << 32,
            thin: w[i + 12..i + 268].to_vec(), thick: w[i + 268..s].to_vec(), strips: w[s..e].to_vec(),
        });
        i = e;
    }
    out
}

/// The buffers every arm runs in.
struct Bufs {
    a: Box<Arena>,
    v: Vec<u8>,
    image: Vec<u32>,
}

impl Bufs {
    fn new() -> Self {
        let zero = Node { side: [owned::Link { prev: 0, next: 0 }; 2], width: 0, word: 0 };
        let a: Box<[Node]> = vec![zero; 65536].into_boxed_slice();
        Bufs { a: a.try_into().unwrap(), v: vec![0xA5; 1 << 20], image: vec![0; 2 * 21844] }
    }
}

const ARMS: [&str; 13] = [
    "rust-general", "rust-v6", "rust-bm8", "rust-owned16", "rust-owned32", "rust-owned-sized",
    "blood-v6-first", "blood-v6-16", "blood-v6-32", "blood-owned16", "blood-owned32",
    "blood-v6-sized", "blood-owned-sized",
];

/// The first of the arms built in Blood.
const BLOOD: usize = 6;

fn construct(arm: usize, c: &Case, b: &mut Bufs) -> [u32; 3] {
    let ns = c.strips.len() / 3;
    let mut out = [0; 3];
    let v = &mut b.v[..c.vlen];
    // SAFETY: disjoint live buffers of the lengths passed
    unsafe {
        if arm < BLOOD {
            mibz2_construct(ns, c.n, c.m, c.thin.as_ptr(), c.thick.as_ptr(), c.strips.as_ptr(),
                b.image.as_mut_ptr(), b.a.as_mut_ptr().cast(), 4 * 65536, v.as_mut_ptr(), v.len(), &mut out);
        } else {
            bl_construct(c.n, c.m, c.thin.as_ptr(), 256, c.thick.as_ptr(), 256, c.strips.as_ptr(), ns,
                b.image.as_mut_ptr(), ns, &mut *b.a, v.as_mut_ptr(), v.len(), &mut out);
        }
    }
    out
}

fn eliminate(arm: usize, c: &Case, b: &mut Bufs, nodes: u32, limit: u32, rows: u32) -> [u32; 4] {
    let mut out = [0; 4];
    let v = &mut b.v[..c.vlen];
    match arm {
        // SAFETY: the constructor's output in the buffers it was built in
        0..=2 => unsafe {
            mibz2_eliminate(arm as u32, b.a.as_mut_ptr().cast(), 4 * 65536, v.as_mut_ptr(), v.len(),
                limit as usize, nodes, rows, 0, &mut out)
        },
        3 | 4 => {
            let mut t = Tape { v, stop: 256, limit, failed: false };
            out = if arm == 3 { owned::induce::<16, _>(&mut b.a, &mut t, rows) } else { owned::induce::<32, _>(&mut b.a, &mut t, rows) };
        }
        5 => {
            let v: &mut [u8; 524320] = (&mut b.v[..524320]).try_into().unwrap();
            let mut t = Tape { v, stop: 256, limit, failed: false };
            out = owned::induce::<32, _>(&mut b.a, &mut t, rows);
        }
        11 | 12 => unsafe {
            let v: *mut [u8; 524320] = (&mut b.v[..524320]).try_into().map(|v: &mut [u8; 524320]| v as *mut _).unwrap();
            bl_induce_sized((arm - BLOOD) as u32 - 5, &mut *b.a, v, limit, rows, &mut out)
        },
        _ => unsafe {
            bl_induce((arm - BLOOD) as u32, &mut *b.a, v.as_mut_ptr(), v.len(), limit, rows, &mut out)
        },
    }
    out
}

/// One order: each piece's id, first row, width and word
fn order(b: &Bufs, side: usize) -> Vec<(u16, u32, u32, &[u8])> {
    let (mut out, mut id, mut at, mut before) = (Vec::new(), b.a[0].side[side].next, 0, 0);
    while id != 0 {
        let n = &b.a[id as usize];
        assert_eq!(n.side[side].prev, before, "the order reads the same both ways");
        let p = (n.word & 0x7FFFF) as usize;
        let len = match n.word >> 19 {
            8191 => u32::from_le_bytes(b.v[p - 4..p].try_into().unwrap()) as usize,
            k => k as usize,
        };
        out.push((id, at, n.width, &b.v[p..p + len]));
        at += n.width;
        (before, id) = (id, n.side[side].next);
        assert!(out.len() < 65536);
    }
    assert_eq!(b.a[0].side[side].prev, before);
    out
}

/// The exchange as a map on rows, and each row's piece's word: `WordIET.eval`, `WordIET.wordAt`
fn expand(b: &Bufs) -> (Vec<u32>, Vec<&[u8]>) {
    let (top, bot) = (order(b, 0), order(b, 1));
    let mut start = vec![u32::MAX; 65536];
    for p in &bot {
        assert_eq!(start[p.0 as usize], u32::MAX);
        start[p.0 as usize] = p.1;
    }
    assert_eq!(top.len(), bot.len());
    let (mut map, mut word) = (Vec::new(), Vec::new());
    for p in &top {
        assert!(p.2 > 0 && start[p.0 as usize] != u32::MAX, "both orders hold the same pieces");
        for k in 0..p.2 {
            map.push(start[p.0 as usize] + k);
            word.push(p.3);
        }
    }
    (map, word)
}

/// `WordIET.Represents`, by walking: the first return of `map` to its first `m` rows and the
/// words met on the way (`firstReturn`, `returnWord`), with no elimination. Last: whether some
/// row is on no retained row's orbit, so that an elimination closes an orbit.
fn first_return(map: &[u32], word: &[&[u8]], m: u32) -> (Vec<u32>, Vec<u8>, Vec<usize>, bool) {
    let (mut to, mut text, mut ends, mut walked) = (Vec::new(), Vec::new(), vec![0], 0usize);
    for i in 0..m {
        let mut k = i;
        loop {
            text.extend_from_slice(word[k as usize]);
            k = map[k as usize];
            walked += 1;
            if k < m {
                break;
            }
        }
        to.push(k);
        // `returnWord` is the walk's letters reversed: LF walks the text backwards (each word
        // here is at most one byte)
        text[ends[i as usize]..].reverse();
        ends.push(text.len());
    }
    assert!(walked <= map.len());
    (to, text, ends, walked < map.len())
}

/// Every arm on one block against the walk; `insitu` also holds it to the decoder's own run.
/// Whether the tape failed.
fn check(c: &Case, b: &mut Bufs, insitu: bool) -> (bool, bool) {
    let built = construct(0, c, b);
    let arena = b.a[..built[0] as usize].to_vec();
    assert!(ARMS[BLOOD - 1].starts_with("rust") && ARMS[BLOOD].starts_with("blood"));
    let blood = construct(BLOOD, c, b);
    assert_eq!(built, blood);
    assert!(arena[..] == b.a[..built[0] as usize], "the constructors differ");
    if insitu {
        assert_eq!(built, [c.nodes, c.widest, c.limit]);
    }
    let (to, text, ends, closed) = {
        let (map, word) = expand(b);
        assert_eq!(map.len(), (c.n + c.m) as usize);
        first_return(&map, &word, c.m)
    };
    let mut want = None;
    for arm in 0..ARMS.len() {
        construct(arm, c, b);
        let out = eliminate(arm, c, b, built[0], built[2], c.n);
        let first = *want.get_or_insert(out);
        assert_eq!(out, first, "{}", ARMS[arm]);
        if out[3] != 0 {
            continue;
        }
        assert_eq!(out[0], 0);
        let hash = unsafe {
            mibz2_state_hash(b.a.as_mut_ptr().cast(), 4 * 65536, b.v.as_mut_ptr(), c.vlen, built[2] as usize, out[2] as usize)
        };
        if insitu {
            assert_eq!((out[1], out[2], hash), (c.steps, c.stop, c.hash), "{} against the decoder's run", ARMS[arm]);
        }
        let (map, word) = expand(b);
        assert_eq!(map, to, "{}: the exchange is not the first-return map", ARMS[arm]);
        for (i, w) in word.iter().enumerate() {
            assert!(*w == &text[ends[i]..ends[i + 1]], "{}: row {i}'s orbit word", ARMS[arm]);
        }
    }
    (want.unwrap()[3] != 0, closed)
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// A random column's thick strips on retained ranks (as mibz2's `retained_generated_orders`)
fn random(g: &mut Rng) -> Case {
    let (sigma, count, wide) = (1 + g.below(6), 1 + g.below(80), [33, 300, 9000][g.below(3) as usize]);
    let mut runs: Vec<(usize, u32)> = Vec::new();
    for _ in 0..count {
        let c = (g.below(sigma) * 41) as usize;
        let w = 1 + g.below(wide) as u32;
        match runs.last_mut() {
            Some(r) if r.0 == c => r.1 += w,
            _ => runs.push((c, w)),
        }
    }
    let n: u32 = runs.iter().map(|r| r.1).sum();
    let p = g.below(u64::from(n)) as u32;
    let (mut thin, mut thick, mut strips) = (vec![0u32; 256], vec![0u32; 256], Vec::new());
    let (mut x, mut m) = (0, 0);
    let mut piece = |c: usize, x: u32, w: u32, keep: bool| {
        if w != 0 && keep {
            thin[c] += w;
            m += w;
        } else if w != 0 {
            strips.extend([x, thin[c], w << 8 | c as u32]);
            thick[c] += 1;
        }
    };
    for (c, w) in runs {
        if w > 16 && (x..x + w).contains(&p) {
            piece(c, x, p - x, false);
            piece(c, p, 1, true);
            piece(c, p + 1, x + w - p - 1, false);
        } else {
            piece(c, x, w, w <= 16);
        }
        x += w;
    }
    let vlen = [4128, 4128 + g.below(9000) as usize, 1 << 19][g.below(3) as usize];
    Case { n, m, nodes: 0, widest: 0, steps: 0, stop: 0, vlen, limit: 0, hash: 0, thin, thick, strips }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut b = Bufs::new();
    match args[0].as_str() {
        "verify" => {
            for path in &args[1..] {
                let cases = load(path);
                // a real block is one orbit: nothing fills the tape, and nothing closes
                assert!(!cases.iter().map(|c| check(c, &mut b, true)).any(|(full, closed)| full || closed));
                let steps: u64 = cases.iter().map(|c| u64::from(c.steps)).sum();
                println!("{path}: {} blocks, {steps} steps, {} arms: constructor arenas identical; state equals the decoder's own; exchange and orbit words equal the walked first return on every retained row", cases.len(), ARMS.len());
            }
        }
        "fuzz" => {
            let (mut g, count) = (Rng(0x1ce4_e5b9), args[1].parse::<u32>().unwrap());
            let (mut failed, mut escaped, mut refused, mut closed) = (0, 0, 0, 0);
            for _ in 0..count {
                let c = random(&mut g);
                let (full, close) = check(&c, &mut b, false);
                (failed, closed) = (failed + u32::from(full), closed + u32::from(close));
                escaped += u32::from(b.a[1..200].iter().any(|n| n.word >> 19 == 8191));
                // more rows than the lists hold: refused with rows left, like the general loop's assertion
                for arm in 3..ARMS.len() {
                    let built = construct(arm, &c, &mut b);
                    let out = eliminate(arm, &c, &mut b, built[0], built[2], c.n + c.m + 1);
                    assert!(out[0] != 0 && unsafe { blood_last_trap_code() } == 0, "{} {out:?}", ARMS[arm]);
                    refused += 1;
                }
            }
            println!("fuzz: {count} columns, {closed} closed an orbit no retained row is on, {failed} filled the tape, {escaped} held an escaped word, {refused} over-long eliminations refused");
        }
        // run ARM CAPTURE [construct]: one pass of one arm, for instruction counts
        "run" => {
            let arm = ARMS.iter().position(|a| *a == args[1]).unwrap();
            let mut sum = 0u64;
            for c in load(&args[2]) {
                let built = construct(arm, &c, &mut b);
                if args.get(3).is_none() {
                    sum += u64::from(eliminate(arm, &c, &mut b, built[0], built[2], c.n)[1]);
                }
            }
            println!("{} {sum}", args[1]);
        }
        // call: ns for an elimination of no rows, the entry's fixed cost
        "call" => {
            let mut b = Bufs::new();
            let c = &load(&args[1])[0];
            for arm in 0..ARMS.len() {
                let built = construct(arm, c, &mut b);
                let t = Instant::now();
                for _ in 0..10_000 {
                    std::hint::black_box(eliminate(arm, c, &mut b, built[0], built[2], 0));
                }
                println!("{:18}{:>8.1} ns a call", ARMS[arm], t.elapsed().as_nanos() as f64 / 1e4);
            }
        }
        // time CAPTURE ROUNDS OUT.tsv: arm by round, ns summed over blocks, the arms in a new random order at each block
        "time" => {
            let (cases, rounds) = (load(&args[1]), args[2].parse::<usize>().unwrap());
            let steps: f64 = cases.iter().map(|c| f64::from(c.steps)).sum();
            let k = ARMS.len();
            let mut con = vec![vec![0f64; rounds]; k];
            let mut eli = con.clone();
            let (mut order, mut rng): (Vec<usize>, u64) = ((0..k).collect(), 1);
            for r in 0..rounds {
                for c in &cases {
                    for j in (1..k).rev() {
                        rng = rng.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
                        order.swap(j, (rng >> 33) as usize % (j + 1));
                    }
                    for &arm in &order {
                        let t0 = Instant::now();
                        let built = construct(arm, c, &mut b);
                        let t1 = Instant::now();
                        let out = eliminate(arm, c, &mut b, built[0], built[2], c.n);
                        let t2 = Instant::now();
                        assert_eq!((out[1], out[2]), (c.steps, c.stop));
                        con[arm][r] += (t1 - t0).as_nanos() as f64;
                        eli[arm][r] += (t2 - t1).as_nanos() as f64;
                    }
                }
            }
            let mut tsv = String::from("arm\tround\tconstruct_ns\teliminate_ns\n");
            for arm in 0..k {
                for r in 0..rounds {
                    tsv += &format!("{}\t{r}\t{}\t{}\n", ARMS[arm], con[arm][r], eli[arm][r]);
                }
            }
            std::fs::write(&args[3], tsv).unwrap();
            println!("{} blocks, {rounds} rounds; ns a step (median), total/rust-bm8 paired by round (median, quartiles)", cases.len());
            println!("{:18}{:>10}{:>11}{:>8}{:>9}{:>18}", "arm", "construct", "eliminate", "total", "ratio", "quartiles");
            for arm in 0..k {
                let mut t: Vec<f64> = (0..rounds).map(|r| con[arm][r] + eli[arm][r]).collect();
                let mut q: Vec<f64> = (0..rounds).map(|r| t[r] / (con[2][r] + eli[2][r])).collect();
                let ratio = median(&mut q);
                let (lo, hi) = (q[rounds / 4], q[rounds * 3 / 4]);
                println!("{:18}{:>10.2}{:>11.2}{:>8.2}{ratio:>9.4}    [{lo:.4}, {hi:.4}]", ARMS[arm],
                    median(&mut con[arm].clone()) / steps, median(&mut eli[arm].clone()) / steps, median(&mut t) / steps);
            }
        }
        // census CAPTURE: how often a step moves no piece (the tail goes straight back to the tail)
        "census" => {
            let mut n = [0u64; 6];
            for c in load(&args[1]) {
                construct(3, &c, &mut b);
                let mut left = c.n;
                // the abstract step on the arena, counting
                while left != 0 {
                    let (x, y) = (b.a[0].side[0].prev, b.a[0].side[1].prev);
                    let (aw, bw) = (b.a[x as usize].width, b.a[y as usize].width);
                    let kind = if x == y { 0 } else if aw < bw { 1 } else if aw > bw { 2 } else { 3 };
                    n[kind] += 1;
                    n[4] += u64::from(kind == 1 && b.a[x as usize].side[0].prev == y || kind == 2 && b.a[y as usize].side[1].prev == x);
                    n[5] += u64::from(kind == 3 && b.a[x as usize].side[0].prev == y);
                    let mut out = [0; 4];
                    // SAFETY: as `eliminate`; one step's rows, so exactly one step
                    unsafe { mibz2_eliminate(0, b.a.as_mut_ptr().cast(), 4 * 65536, b.v.as_mut_ptr(), b.v.len(), 1 << 19, c.nodes, aw.min(bw), 0, &mut out) };
                    assert_eq!(out[1], 1);
                    left -= aw.min(bw);
                }
            }
            println!("steps: self-close {} top-loses {} bottom-loses {} equal {}; strict with no move {}; equal with no move {}", n[0], n[1], n[2], n[3], n[4], n[5]);
        }
        other => panic!("{other}?"),
    }
}
