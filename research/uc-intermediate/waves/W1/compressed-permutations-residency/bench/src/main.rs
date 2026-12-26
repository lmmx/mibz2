//! Isolated VM bench for body A (wiring-free composed chase). Evidence class E2 (VM timings): it may only
//! REJECT. It never touches the mibz2 crate. Kernels:
//!   open<BITS,12>  replica of the shipped `run_out_u16_const_bits::<BITS, 12>` (src/open/out_tail_tour.rs
//!                  :1606-1725) on Open's 4-byte links with the 96 anchor sentinels;
//!   qc<BITS,L>     the same loop, where a hop composes the front's queue with the D-ordered band directory:
//!                  x = s & mask; w = W[x>>5]; b = (w>>32) + popcnt((u32)w << (~x & 31)) - 1; d = DB[b];
//!                  s' = (d >> 32) | Q16[x + (i32)d].
//! Both must write identical page tapes (checked every run). Also times the directory constructor
//! (bit set, prefix, rank scatter) from k-order band records.
//! Usage: qc-bench REPS FILE.qc [FILE.qc ...]
use std::time::Instant;

const N: usize = 96;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const PAGE_BYTES: usize = 512;
const NONE_PAGE: u16 = u16::MAX;

struct Blk {
    name: String,
    m: usize,
    bits: u32,
    stop: u32,
    root: u32,
    links: Vec<u32>,
    initial: [u32; N],
    w: Vec<u64>,
    db: Vec<u64>,
    q16: Vec<u16>,
    rec: Vec<[u32; 4]>,
    pages: usize,
}

fn rd<T: Copy + Default, const S: usize>(b: &[u8], at: &mut usize, n: usize, f: fn([u8; S]) -> T) -> Vec<T> {
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let o = *at + i * S;
        v.push(f(b[o..o + S].try_into().unwrap()));
    }
    *at += n * S;
    v
}

fn load(path: &str) -> Blk {
    let b = std::fs::read(path).expect("read");
    let mut at = 0usize;
    let h: Vec<u64> = rd::<u64, 8>(&b, &mut at, 9, u64::from_le_bytes);
    let (m, bits, stop, root) = (h[0] as usize, h[1] as u32, h[2] as u32, h[3] as u32);
    let links = rd::<u32, 4>(&b, &mut at, m, u32::from_le_bytes);
    let init = rd::<u32, 4>(&b, &mut at, N, u32::from_le_bytes);
    let w = rd::<u64, 8>(&b, &mut at, h[4] as usize, u64::from_le_bytes);
    let db = rd::<u64, 8>(&b, &mut at, h[5] as usize, u64::from_le_bytes);
    let q16 = rd::<u16, 2>(&b, &mut at, h[6] as usize, u16::from_le_bytes);
    let flat = rd::<u32, 4>(&b, &mut at, 4 * h[7] as usize, u32::from_le_bytes);
    assert_eq!(at, b.len());
    let rec = flat.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
    Blk {
        name: path.rsplit('/').next().unwrap().to_string(),
        m,
        bits,
        stop,
        root,
        links,
        initial: init.try_into().unwrap(),
        w,
        db,
        q16,
        rec,
        pages: h[8] as usize,
    }
}

trait Hop {
    unsafe fn hop(&self, s: u32) -> u32;
}

struct OpenHop<const BITS: u32> {
    links: *const u32,
}
impl<const BITS: u32> Hop for OpenHop<BITS> {
    #[inline(always)]
    unsafe fn hop(&self, s: u32) -> u32 {
        *self.links.add((s & ((1u32 << BITS) - 1)) as usize)
    }
}

struct QHop<const BITS: u32> {
    w: *const u64,
    db: *const u64,
    q: *const u16,
}
impl<const BITS: u32> Hop for QHop<BITS> {
    #[inline(always)]
    unsafe fn hop(&self, s: u32) -> u32 {
        let x = s & ((1u32 << BITS) - 1);
        let wv = *self.w.add((x >> 5) as usize);
        let low = (wv as u32) << (!x & 31);
        let b = ((wv >> 32) as u32 + low.count_ones()) as usize - 1;
        let d = *self.db.add(b);
        let idx = (x as i32).wrapping_add(d as u32 as i32) as usize;
        ((d >> 32) as u32) | (*self.q.add(idx) as u32)
    }
}

/// One-line directory (body A, best layout tried): per 32-row granule a 32-B record
/// [gpre << 32 | starts bitmap (bit 0 forced), 3 entries]; entries past 3 come from `ovf` (all granule entries,
/// concatenated). A forced split at the granule start needs no new value: a piece is one translation.
struct QLineHop<const BITS: u32> {
    rec: *const [u64; 4],
    ovf: *const u64,
    q: *const u16,
}
impl<const BITS: u32> Hop for QLineHop<BITS> {
    #[inline(always)]
    unsafe fn hop(&self, s: u32) -> u32 {
        let x = s & ((1u32 << BITS) - 1);
        let r = self.rec.add((x >> 5) as usize);
        let h = (*r)[0];
        let local = ((h as u32) << (!x & 31)).count_ones() as usize - 1;
        let p = if local < 3 { (r as *const u64).add(1 + local) } else { self.ovf.add((h >> 32) as usize + local) };
        let d = *p;
        let idx = (x as i32).wrapping_add(d as u32 as i32) as usize;
        ((d >> 32) as u32) | (*self.q.add(idx) as u32)
    }
}

fn build_line(w: &[u64], db: &[u64]) -> (Vec<[u64; 4]>, Vec<u64>) {
    let mut rec = Vec::with_capacity(w.len());
    let mut ovf = Vec::new();
    for (g, &wv) in w.iter().enumerate() {
        let bm = (wv as u32) | 1;
        let pre = (wv >> 32) as usize; // starts strictly before the granule
        let first = if (wv as u32) & 1 == 1 { pre } else { pre - 1 }; // piece covering row 32g
        let k = bm.count_ones() as usize;
        let gpre = ovf.len();
        let mut e = [0u64; 3];
        for j in 0..k {
            let v = db[first + j];
            ovf.push(v);
            if j < 3 {
                e[j] = v;
            }
        }
        let _ = g;
        rec.push([((gpre as u64) << 32) | u64::from(bm), e[0], e[1], e[2]]);
    }
    (rec, ovf)
}

struct Out {
    pre: Vec<u8>,
    next_page: Vec<u16>,
    head: [u16; N],
    tail: [u16; N],
    tlen: [u16; N],
    path: [usize; N],
    pages: usize,
    rounds: usize,
}

fn trace_cycle(f: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut s = 0usize;
    for (i, p) in path.iter_mut().enumerate() {
        *p = s;
        s = *f.get(s)?;
        if s >= N || (s == 0 && i + 1 < N) {
            return None;
        }
    }
    (s == 0).then_some(path)
}

/// The shipped loop shape with a pluggable hop (`h.hop(state)` returns the next link word).
#[inline(never)]
unsafe fn chase<H: Hop, const BITS: u32, const L: usize>(
    h: &H,
    initial: &[u32; N],
    m: usize,
    root: u32,
    stop: u32,
    max_pages: usize,
    o: &mut Out,
) -> Option<()> {
    let mask: u32 = (1u32 << BITS) - 1;
    let n = o.pre.len();
    o.next_page.clear();
    o.head = [NONE_PAGE; N];
    o.tail = [NONE_PAGE; N];
    o.tlen = [0; N];
    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; L];
    let mut next = L;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;
    let mut rounds = 0usize;
    while complete < N {
        rounds += 1;
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                batch[lane][step] = (x >> BITS) as u16;
                state[lane] = h.hop(x);
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> BITS) == stop;
            let len = if done { batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM) } else { QUANTUM };
            taken += len;
            if taken > m || len == 0 {
                return None;
            }
            let mut tpage = o.tail[part];
            let mut tlen = usize::from(o.tlen[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                o.next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    o.head[part] = p;
                } else {
                    o.next_page[usize::from(tpage)] = p;
                }
                o.tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = n - (usize::from(tpage) + 1) * PAGE_BYTES + tlen * 2;
            std::ptr::copy_nonoverlapping(batch[lane].as_ptr().cast::<u8>(), o.pre.as_mut_ptr().add(base), len * 2);
            o.tlen[part] = (tlen + len) as u16;
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    return None;
                }
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }
    if taken != m {
        return None;
    }
    o.path = trace_cycle(&follower)?;
    o.pages = num_pages;
    o.rounds = rounds;
    Some(())
}

fn new_out(b: &Blk) -> Out {
    Out {
        pre: vec![0u8; b.pages * PAGE_BYTES],
        next_page: Vec::with_capacity(b.pages),
        head: [0; N],
        tail: [0; N],
        tlen: [0; N],
        path: [0; N],
        pages: 0,
        rounds: 0,
    }
}

/// Spell the page tape back to a code sequence in tour order (for the equality check).
fn codes(o: &Out) -> Vec<u16> {
    let n = o.pre.len();
    let mut v = Vec::new();
    for &s in &o.path {
        let mut p = o.head[s];
        while p != NONE_PAGE {
            let cnt = if o.next_page[usize::from(p)] == NONE_PAGE { usize::from(o.tlen[s]) } else { PAGE_CODES };
            let st = n - (usize::from(p) + 1) * PAGE_BYTES;
            for j in 0..cnt {
                v.push(u16::from_le_bytes([o.pre[st + 2 * j], o.pre[st + 2 * j + 1]]));
            }
            p = o.next_page[usize::from(p)];
        }
    }
    v
}

#[derive(Clone, Copy)]
enum K {
    Open,
    Q12,
    Q8,
    L8,
    L10,
}

fn run(b: &Blk, k: K, o: &mut Out, line: &(Vec<[u64; 4]>, Vec<u64>)) -> u64 {
    let (rp, op, qp) = (line.0.as_ptr(), line.1.as_ptr(), b.q16.as_ptr());
    let t = Instant::now();
    let r = unsafe {
        match (k, b.bits) {
            (K::Open, 17) => chase::<_, 17, 12>(&OpenHop::<17> { links: b.links.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::Open, 18) => chase::<_, 18, 12>(&OpenHop::<18> { links: b.links.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::Q12, 17) => chase::<_, 17, 12>(&QHop::<17> { w: b.w.as_ptr(), db: b.db.as_ptr(), q: b.q16.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::Q12, 18) => chase::<_, 18, 12>(&QHop::<18> { w: b.w.as_ptr(), db: b.db.as_ptr(), q: b.q16.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::Q8, 17) => chase::<_, 17, 8>(&QHop::<17> { w: b.w.as_ptr(), db: b.db.as_ptr(), q: b.q16.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::Q8, 18) => chase::<_, 18, 8>(&QHop::<18> { w: b.w.as_ptr(), db: b.db.as_ptr(), q: b.q16.as_ptr() }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::L8, 17) => chase::<_, 17, 8>(&QLineHop::<17> { rec: rp, ovf: op, q: qp }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::L8, 18) => chase::<_, 18, 8>(&QLineHop::<18> { rec: rp, ovf: op, q: qp }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::L10, 17) => chase::<_, 17, 10>(&QLineHop::<17> { rec: rp, ovf: op, q: qp }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            (K::L10, 18) => chase::<_, 18, 10>(&QLineHop::<18> { rec: rp, ovf: op, q: qp }, &b.initial, b.m, b.root, b.stop, b.pages, o),
            _ => panic!("bits {} not benched", b.bits),
        }
    };
    let ns = t.elapsed().as_nanos() as u64;
    r.expect("chase refused");
    ns
}

/// Directory constructor from k-order band records [dst, span, delta, hi]: zero, set bits, prefix, rank scatter.
#[inline(never)]
fn build_dir(rec: &[[u32; 4]], w: &mut [u64], db: &mut [u64]) {
    w.iter_mut().for_each(|x| *x = 0);
    for r in rec {
        let d = r[0];
        w[(d >> 5) as usize] |= 1u64 << (d & 31);
    }
    let mut pre = 0u64;
    for x in w.iter_mut() {
        let c = u64::from((*x as u32).count_ones());
        *x |= pre << 32;
        pre += c;
    }
    for r in rec {
        let d = r[0];
        let wv = w[(d >> 5) as usize];
        let low = (wv as u32) << (!d & 31);
        let b = ((wv >> 32) as u32 + low.count_ones()) as usize - 1;
        db[b] = (u64::from(r[3]) << 32) | u64::from(r[2]);
    }
}

/// Core clock in GHz from a dependent add chain (exactly 1 add a cycle on this core family). Preemption can only
/// lower the reading, so cycles = time x min(before, after) is a conservative (low) cycle count.
#[inline(never)]
fn ghz() -> f64 {
    let n: u64 = 25_000;
    let t = Instant::now();
    let mut x: u64 = 0;
    unsafe {
        std::arch::asm!(
            "2:",
            "add {x}, 1", "add {x}, 1", "add {x}, 1", "add {x}, 1",
            "dec {n}", "jnz 2b",
            x = inout(reg) x, n = inout(reg) n => _, options(nostack));
    }
    std::hint::black_box(x);
    (n * 4) as f64 / t.elapsed().as_nanos() as f64
}

fn timed(b: &Blk, k: K, o: &mut Out, line: &(Vec<[u64; 4]>, Vec<u64>), cyc: &mut Vec<f64>) -> u64 {
    let f1 = ghz();
    let ns = run(b, k, o, line);
    let f2 = ghz();
    cyc.push(ns as f64 * f1.min(f2) / b.m as f64);
    ns
}

/// Contention-robust cycle count: two warming runs, then a timed run bracketed by two short clock readings; a rep is
/// accepted only when the readings agree within 2% (neither was preempted). Returns (min, p25, accepted, ghz).
fn cycles(b: &Blk, k: K, o: &mut Out, line: &(Vec<[u64; 4]>, Vec<u64>), reps: usize) -> (f64, f64, usize, f64) {
    let mut acc = vec![];
    let mut fs = vec![];
    for _ in 0..reps {
        let f1 = ghz();
        run(b, k, o, line);
        run(b, k, o, line);
        let ns = run(b, k, o, line);
        let f2 = ghz();
        if (f1 - f2).abs() < 0.02 * f1.max(f2) {
            let f = 0.5 * (f1 + f2);
            fs.push(f);
            acc.push(ns as f64 * f / b.m as f64);
        }
    }
    if acc.is_empty() {
        return (f64::NAN, f64::NAN, 0, f64::NAN);
    }
    acc.sort_by(|a, b| a.partial_cmp(b).unwrap());
    fs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (acc[0], acc[acc.len() / 4], acc.len(), fs[fs.len() / 2])
}

fn fmin(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::INFINITY, f64::min)
}

fn median(v: &mut [u64]) -> u64 {
    v.sort_unstable();
    // QC_STAT=min reports the least-contended run (the VM is shared); default median
    if std::env::var("QC_STAT").as_deref() == Ok("min") {
        v[0]
    } else {
        v[v.len() / 2]
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let reps: usize = a[1].parse().unwrap();
    println!("block\tm\tbits\tpieces\topen_ns_hop\tq12_ns_hop\tq8_ns_hop\tl8_ns_hop\tl10_ns_hop\tq12_over_open\tq8_over_open\tl8_over_open\tl10_over_open\topen_turns_hop\tq8_turns_hop\tl10_turns_hop\tdir_ns_piece\tline_kib\tovf_hops\texact");
    for f in &a[2..] {
        let b = load(f);
        let mut oo = new_out(&b);
        let mut oq = new_out(&b);
        let mut o8 = new_out(&b);
        let mut ol = new_out(&b);
        let mut ol10 = new_out(&b);
        let line = build_line(&b.w, &b.db);
        // share of hops whose entry index is >= 3 (the overflow path), counted on the real rows
        let mut ovf_hops = 0usize;
        for x in 0..b.m {
            let h = line.0[x >> 5][0];
            if ((h as u32) << (!(x as u32) & 31)).count_ones() > 3 {
                ovf_hops += 1;
            }
        }
        // exactness: identical code sequences and segment order
        run(&b, K::Open, &mut oo, &line);
        run(&b, K::Q12, &mut oq, &line);
        run(&b, K::Q8, &mut o8, &line);
        run(&b, K::L8, &mut ol, &line);
        run(&b, K::L10, &mut ol10, &line);
        let co = codes(&oo);
        assert_eq!(co.len(), b.m);
        assert!(co == codes(&oq) && oo.path == oq.path, "q12 differs on {}", b.name);
        assert!(co == codes(&o8), "q8 differs on {}", b.name);
        assert!(co == codes(&ol) && co == codes(&ol10), "line differs on {}", b.name);
        let mut w2 = vec![0u64; b.w.len()];
        let mut db2 = vec![0u64; b.db.len()];
        build_dir(&b.rec, &mut w2, &mut db2);
        assert!(w2 == b.w && db2 == b.db, "directory constructor differs on {}", b.name);
        if std::env::var("QC_MODE").as_deref() == Ok("cyc") {
            let r: Vec<_> = [K::Open, K::Q8, K::Q12, K::L8]
                .iter()
                .map(|&k| cycles(&b, k, if matches!(k, K::Open) { &mut oo } else { &mut o8 }, &line, reps))
                .collect();
            println!(
                "{}\t{}\t{}\topen {:.2} ({:.2}) n{}\tq8 {:.2} ({:.2}) n{}\tq12 {:.2} ({:.2}) n{}\tl8 {:.2} ({:.2}) n{}\tghz {:.2}\tq8-open {:.2}",
                b.name, b.m, b.bits,
                r[0].0, r[0].1, r[0].2, r[1].0, r[1].1, r[1].2, r[2].0, r[2].1, r[2].2, r[3].0, r[3].1, r[3].2,
                r[1].3, r[1].0 - r[0].0
            );
            continue;
        }
        let (mut to, mut tq, mut t8, mut td, mut tl, mut tl10) = (vec![], vec![], vec![], vec![], vec![], vec![]);
        let (mut co_, mut cq_, mut c8_, mut cl_) = (vec![], vec![], vec![], vec![]);
        for _ in 0..reps {
            to.push(timed(&b, K::Open, &mut oo, &line, &mut co_));
            tq.push(timed(&b, K::Q12, &mut oq, &line, &mut cq_));
            t8.push(timed(&b, K::Q8, &mut o8, &line, &mut c8_));
            tl.push(timed(&b, K::L8, &mut ol, &line, &mut cl_));
            tl10.push(run(&b, K::L10, &mut ol10, &line));
            let t = Instant::now();
            build_dir(&b.rec, &mut w2, &mut db2);
            td.push(t.elapsed().as_nanos() as u64);
            std::hint::black_box(&db2);
        }
        let (mo, mq, m8, md) = (median(&mut to), median(&mut tq), median(&mut t8), median(&mut td));
        let (ml, ml10) = (median(&mut tl), median(&mut tl10));
        eprintln!(
            "CYC\t{}\topen {:.2}\tq12 {:.2}\tq8 {:.2}\tl8 {:.2}\tq8-open {:.2}\tq8/open {:.3}",
            b.name, fmin(&co_), fmin(&cq_), fmin(&c8_), fmin(&cl_), fmin(&c8_) - fmin(&co_), fmin(&c8_) / fmin(&co_)
        );
        let m = b.m as f64;
        println!(
            "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.2}\t{:.1}\t{:.4}\t1",
            b.name,
            b.m,
            b.bits,
            b.db.len(),
            mo as f64 / m,
            mq as f64 / m,
            m8 as f64 / m,
            ml as f64 / m,
            ml10 as f64 / m,
            mq as f64 / mo as f64,
            m8 as f64 / mo as f64,
            ml as f64 / mo as f64,
            ml10 as f64 / mo as f64,
            (oo.rounds * 12 * QUANTUM) as f64 / m,
            (o8.rounds * 8 * QUANTUM) as f64 / m,
            (ol10.rounds * 10 * QUANTUM) as f64 / m,
            md as f64 / b.db.len() as f64,
            (line.0.len() * 32) as f64 / 1024.0,
            ovf_hops as f64 / m
        );
    }
}
