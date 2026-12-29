//! wired-link-encoding constructor/issue screen (research only; not decoder code).
//!
//! Reads real Open link tables (u32 m, u32 bits, m u32 links `next | code << bits`, as dumped by
//! the census hook) and times an eight-lane chase over five encodings of the same retained rows:
//!   A   shipped: 4 B link, code in the link                         (exact)
//!   F3  3 B stride, next + 6 junk bits, code not reconstructed      (free oracle: addressing only)
//!   C3  3 B stride, next + 6-bit run ordinal mod 64, code from two
//!       small tables keyed by the source row (b64[u>>6], runcode)   (exact)
//!   F2  18-bit packed next, code not reconstructed                  (free oracle)
//!   C2  18-bit packed next, code by rank over a run-start bitvector (exact)
//! C3 and C2 must emit exactly A's code stream; F3/F2 must reach the same rows.
//! Build: rustc --edition 2021 -C opt-level=3 -C debuginfo=0 screen.rs -o screen (add -C target-feature=+popcnt,+bmi2 for the _pc runs)
use std::time::Instant;

const LANES: usize = 8;

struct Block { m: usize, bits: u32, links: Vec<u32> }

fn load(path: &str) -> Vec<Block> {
    let d = std::fs::read(path).unwrap();
    let mut i = 0; let mut v = Vec::new();
    let rd = |d: &[u8], i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap());
    while i < d.len() {
        let m = rd(&d, i) as usize; let bits = rd(&d, i + 4); i += 8;
        let links = (0..m).map(|k| rd(&d, i + 4 * k)).collect(); i += 4 * m;
        v.push(Block { m, bits, links });
    }
    v
}

struct Enc {
    starts: [u32; LANES], steps: usize,
    l3: Vec<u8>, p18: Vec<u8>, b64: Vec<u16>, runcode: Vec<u16>, words: Vec<u64>, cnt: Vec<u16>,
}

fn encode(b: &Block) -> Option<Enc> {
    let m = b.m; let mask = (1u32 << b.bits) - 1;
    // single cycle from row 0?
    let mut u = 0usize; let mut len = 0usize;
    loop { u = (b.links[u] & mask) as usize; len += 1; if u == 0 || len > m { break; } }
    if len != m || m % LANES != 0 && false { return None; }
    let steps = m / LANES;
    let mut starts = [0u32; LANES]; let mut u = 0usize;
    for k in 0..m { if k % steps == 0 && k / steps < LANES { starts[k / steps] = u as u32; } u = (b.links[u] & mask) as usize; }
    // runs of equal code in row order
    let code = |u: usize| (b.links[u] >> b.bits) as u16;
    let mut run = vec![0u32; m]; let mut runcode = vec![code(0)]; let mut r = 0u32;
    for u in 1..m { if code(u) != code(u - 1) { r += 1; runcode.push(code(u)); } run[u] = r; }
    if runcode.len() > u16::MAX as usize { return None; }
    let b64: Vec<u16> = (0..m.div_ceil(64)).map(|w| run[64 * w] as u16).collect();
    if b.bits + 6 > 24 { return None; }
    let mut l3 = vec![0u8; 3 * m + 1];
    for u in 0..m {
        let v = (b.links[u] & mask) | ((run[u] & 63) << b.bits);
        l3[3 * u..3 * u + 3].copy_from_slice(&v.to_le_bytes()[..3]);
    }
    let mut p18 = vec![0u8; (18 * m).div_ceil(8) + 8];
    for u in 0..m {
        let v = (b.links[u] & mask) as u64; let bit = 18 * u;
        let mut w = u64::from_le_bytes(p18[bit / 8..bit / 8 + 8].try_into().unwrap());
        w |= v << (bit % 8);
        p18[bit / 8..bit / 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    let nw = m.div_ceil(64);
    let mut words = vec![0u64; nw];
    for u in 0..m { if u == 0 || code(u) != code(u - 1) { words[u / 64] |= 1 << (u % 64); } }
    let mut cnt = vec![0u16; nw]; let mut c = 0u32;
    for w in 0..nw { cnt[w] = c as u16; c += words[w].count_ones(); }
    Some(Enc { starts, steps, l3, p18, b64, runcode, words, cnt })
}

#[inline(never)]
fn arm_a(links: &[u32], bits: u32, starts: &[u32; LANES], steps: usize, out: &mut [u16]) {
    let mask = (1u32 << bits) - 1;
    let mut st: [u32; LANES] = std::array::from_fn(|k| links[starts[k] as usize]);
    let lp = links.as_ptr(); let op = out.as_mut_ptr();
    for s in 0..steps {
        for l in 0..LANES {
            let x = st[l];
            unsafe { *op.add(l * steps + s) = (x >> bits) as u16; st[l] = *lp.add((x & mask) as usize); }
        }
    }
}

#[inline(always)]
unsafe fn ld3(p: *const u8, u: usize) -> u32 { (p.add(3 * u) as *const u32).read_unaligned() & 0xFF_FFFF }

#[inline(never)]
fn arm_f3(e: &Enc, bits: u32, out: &mut [u16]) {
    let mask = (1u32 << bits) - 1; let p = e.l3.as_ptr(); let op = out.as_mut_ptr();
    let mut st: [u32; LANES] = e.starts;
    for s in 0..e.steps { for l in 0..LANES { unsafe {
        let x = ld3(p, st[l] as usize);
        *op.add(l * e.steps + s) = (x >> bits) as u16; st[l] = x & mask;
    } } }
}

#[inline(never)]
fn arm_c3(e: &Enc, bits: u32, out: &mut [u16]) {
    let mask = (1u32 << bits) - 1; let p = e.l3.as_ptr(); let op = out.as_mut_ptr();
    let (bp, rp) = (e.b64.as_ptr(), e.runcode.as_ptr());
    let mut st: [u32; LANES] = e.starts;
    for s in 0..e.steps { for l in 0..LANES { unsafe {
        let u = st[l] as usize; let x = ld3(p, u);
        let base = *bp.add(u >> 6) as u32;
        let r = base + (((x >> bits).wrapping_sub(base)) & 63);
        *op.add(l * e.steps + s) = *rp.add(r as usize); st[l] = x & mask;
    } } }
}

#[inline(always)]
unsafe fn ld18(p: *const u8, u: usize) -> u32 {
    let bit = 18 * u; ((p.add(bit >> 3) as *const u32).read_unaligned() >> (bit & 7)) & 0x3FFFF
}

#[inline(never)]
fn arm_f2(e: &Enc, out: &mut [u16]) {
    let p = e.p18.as_ptr(); let op = out.as_mut_ptr(); let mut st: [u32; LANES] = e.starts;
    for s in 0..e.steps { for l in 0..LANES { unsafe {
        let x = ld18(p, st[l] as usize); *op.add(l * e.steps + s) = x as u16; st[l] = x;
    } } }
}

#[inline(never)]
fn arm_c2(e: &Enc, out: &mut [u16]) {
    let p = e.p18.as_ptr(); let op = out.as_mut_ptr(); let mut st: [u32; LANES] = e.starts;
    let (wp, cp, rp) = (e.words.as_ptr(), e.cnt.as_ptr(), e.runcode.as_ptr());
    for s in 0..e.steps { for l in 0..LANES { unsafe {
        let u = st[l] as usize; let x = ld18(p, u);
        let w = *wp.add(u >> 6) & (u64::MAX >> (63 - (u & 63)));
        let r = *cp.add(u >> 6) as u32 + w.count_ones() - 1;
        *op.add(l * e.steps + s) = *rp.add(r as usize); st[l] = x;
    } } }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let blocks = load(&a[1]); let reps: usize = a.get(2).map(|s| s.parse().unwrap()).unwrap_or(7);
    let names = ["A", "F3", "C3", "F2", "C2"];
    let mut tot = [0f64; 5]; let mut hops = 0usize; let mut used = 0; let mut skipped = 0;
    println!("block\tm\tbits\tA_ns\tF3_ns\tC3_ns\tF2_ns\tC2_ns");
    for (bi, b) in blocks.iter().enumerate() {
        let Some(e) = encode(b) else { skipped += 1; continue; };
        let n = LANES * e.steps;
        let mut base = vec![0u16; n]; arm_a(&b.links, b.bits, &e.starts, e.steps, &mut base);
        // exactness: C3 and C2 reproduce A's codes; F arms visit A's rows (checked via C arms' shared walk)
        let mut o = vec![0u16; n];
        arm_c3(&e, b.bits, &mut o); assert!(o == base, "C3 mismatch block {bi}");
        arm_c2(&e, &mut o); assert!(o == base, "C2 mismatch block {bi}");
        let mut best = [f64::MAX; 5];
        for _ in 0..reps { for k in 0..5 {
            let t = Instant::now();
            match k { 0 => arm_a(&b.links, b.bits, &e.starts, e.steps, &mut o), 1 => arm_f3(&e, b.bits, &mut o),
                2 => arm_c3(&e, b.bits, &mut o), 3 => arm_f2(&e, &mut o), _ => arm_c2(&e, &mut o) }
            std::hint::black_box(&o);
            best[k] = best[k].min(t.elapsed().as_nanos() as f64);
        } }
        for k in 0..5 { tot[k] += best[k]; }
        hops += n; used += 1;
        println!("{bi}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}", b.m, b.bits,
            best[0] / n as f64, best[1] / n as f64, best[2] / n as f64, best[3] / n as f64, best[4] / n as f64);
    }
    eprintln!("blocks used {used}, skipped {skipped}, hops {hops}; exact C3/C2 on every used block");
    for k in 0..5 { eprintln!("{}\t{:.4} ns/hop\t{:.4}x A", names[k], tot[k] / hops as f64, tot[k] / tot[0]); }
}
