//! x4-dig clean-sheet: per-block inversion-kernel rates on the real Wikidata L columns
//! (research only). Records every block's (L, counts, origin) through decode_with, then times
//! each kernel standalone on one thread over all blocks, output checked byte for byte against
//! `Plain`. usage: rates FILE ROUNDS
use mibz2::bwt::{InverseBwt, OpenCells, Plain, Segmented};
use std::sync::Mutex;

struct Blk { ll: Vec<u8>, counts: [u32; 256], orig: u32 }
static REC: Mutex<Vec<Blk>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Recorder(Plain);
impl InverseBwt for Recorder {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        REC.lock().unwrap().push(Blk { ll: ll.to_vec(), counts: *counts, orig: orig_ptr });
        self.0.invert(ll, counts, orig_ptr, out)
    }
}

fn cpu_ns() -> u128 {
    let mut ts = [0i64; 2];
    extern "C" { fn clock_gettime(c: i32, t: *mut [i64; 2]) -> i32; }
    unsafe { clock_gettime(3, &mut ts) }; // CLOCK_THREAD_CPUTIME_ID
    ts[0] as u128 * 1_000_000_000 + ts[1] as u128
}

fn time<I: InverseBwt>(name: &str, blocks: &[Blk], want: &[Vec<u8>], rounds: usize) {
    let mut k = I::default();
    let mut out = Vec::new();
    let mut best = u128::MAX;
    let mut all = Vec::new();
    for _ in 0..rounds {
        let t0 = cpu_ns();
        for b in blocks {
            out.clear();
            k.invert(&b.ll, &b.counts, b.orig, &mut out);
            std::hint::black_box(&out);
        }
        let t = cpu_ns() - t0;
        best = best.min(t);
        all.push(t);
    }
    for (b, w) in blocks.iter().zip(want) {
        out.clear();
        k.invert(&b.ll, &b.counts, b.orig, &mut out);
        assert!(&out == w, "{name} differs");
    }
    all.sort();
    let n: usize = blocks.iter().map(|b| b.ll.len()).sum();
    println!("{name}: rows {n} median {:.1} ms best {:.1} ms = {:.3} ns/row (median)", all[all.len() / 2] as f64 / 1e6, best as f64 / 1e6, all[all.len() / 2] as f64 / n as f64);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let rounds: usize = a[2].parse().unwrap();
    let out = mibz2::decode_with::<Recorder>(&data, mibz2::Kernels::detect()).unwrap();
    assert!(out == mibz2::decode(&data).unwrap());
    let blocks = std::mem::take(&mut *REC.lock().unwrap());
    // census: rows, runs
    let (mut n, mut r, mut lens) = (0usize, 0usize, Vec::new());
    for b in &blocks {
        n += b.ll.len();
        let rr = 1 + b.ll.windows(2).filter(|w| w[0] != w[1]).count();
        r += rr;
        lens.push(b.ll.len());
    }
    lens.sort();
    println!("blocks {} rows {n} runs {r} rows/run {:.2} output {} median block rows {}", blocks.len(), n as f64 / r as f64, out.len(), lens[lens.len() / 2]);
    let want: Vec<Vec<u8>> = blocks.iter().map(|b| { let mut o = Vec::new(); Plain::default().invert(&b.ll, &b.counts, b.orig, &mut o); o }).collect();
    // Floor oracle for every byte-per-step inversion: the walk order of rows is given for
    // free (precomputed outside timing); the timed work is only out[i] = L[order[i]].
    {
        let orders: Vec<Vec<u32>> = blocks.iter().map(|b| {
            // LF via counting (outside timing), walked from the origin as Plain does
            let n = b.ll.len();
            let mut c = [0u32; 256]; let mut s = 0u32;
            for i in 0..256 { c[i] = s; s += b.counts[i]; }
            let mut t = vec![0u32; n];
            for (i, &x) in b.ll.iter().enumerate() { t[c[x as usize] as usize] = i as u32; c[x as usize] += 1; }
            let mut o = Vec::with_capacity(n);
            let mut p = t[b.orig as usize];
            for _ in 0..n { o.push(p); p = t[p as usize]; }
            o
        }).collect();
        let mut ok = true;
        for ((b, o), w) in blocks.iter().zip(&orders).zip(&want) {
            let got: Vec<u8> = o.iter().map(|&i| b.ll[i as usize]).collect();
            ok &= &got == w;
        }
        let mut all = Vec::new();
        let mut buf = vec![0u8; 1 << 20];
        for _ in 0..rounds {
            let t0 = cpu_ns();
            for (b, o) in blocks.iter().zip(&orders) {
                let ll = &b.ll[..];
                for (d, &i) in buf.iter_mut().zip(o) { *d = ll[i as usize]; }
                std::hint::black_box(&buf);
            }
            all.push(cpu_ns() - t0);
        }
        all.sort();
        println!("floor oracle (order free, gather only): exact {ok} median {:.1} ms = {:.3} ns/row", all[all.len()/2] as f64 / 1e6, all[all.len()/2] as f64 / n as f64);
    }
    time::<Plain>("plain T-vector walk (K1)", &blocks, &want, rounds);
    time::<Segmented>("segmented 32-lane walk (K1+K3)", &blocks, &want, rounds);
    time::<OpenCells>("open (current structure, invert API)", &blocks, &want, rounds);
}
