//! Per-block scanner and worker (production OpenCells `decode_block`) time, best of PASSES, one thread.
//! Copy into examples/ to build. KEEP_LEN=1 keeps `out`'s length between blocks.
use mibz2::stream::{Event, Scanner, SliceSource};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let passes: usize = a.get(2).map_or(5, |s| s.parse().unwrap());
    let k = mibz2::Kernels::detect();
    let mut rows: Vec<(usize, usize, usize, f64, f64, u64)> = Vec::new();
    let mut scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
    for pass in 0..passes {
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut out = Vec::new();
        let mut i = 0;
        let mut prev_bit = 0u64;
        loop {
            let t = Instant::now();
            let ev = sc.next(std::mem::take(&mut syms)).unwrap();
            let s_ns = t.elapsed().as_nanos() as f64;
            let Event::Block { symbols: b, .. } = ev else { break };
            if std::env::var_os("KEEP_LEN").is_none() { out.clear(); }
            let t = Instant::now();
            mibz2::decode_block(&b, k, &mut scratch, &mut out).unwrap();
            let w_ns = t.elapsed().as_nanos() as f64;
            std::hint::black_box(&out);
            if pass == 0 {
                rows.push((b.syms.len(), out.len(), b.max_len as usize, s_ns, w_ns, prev_bit));
            } else {
                rows[i].3 = rows[i].3.min(s_ns);
                rows[i].4 = rows[i].4.min(w_ns);
            }
            let _ = &mut prev_bit;
            syms = b.syms;
            i += 1;
        }
    }
    println!("i\tsyms\tout\tmax_len\ts_ns\tw_ns");
    for (i, r) in rows.iter().enumerate() {
        println!("{}\t{}\t{}\t{}\t{:.0}\t{:.0}", i, r.0, r.1, r.2, r.3, r.4);
    }
}
