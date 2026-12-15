use std::hint::black_box as opaque;
type Compact = block::CompactSymbols;
fn load_dense(data: &[u8], limit: usize) -> Vec<Compact> {
    let mut r = stream::Scanner::new(stream::SliceSource(data));
    let mut blocks = Vec::new();
    while blocks.len() < limit {
        match r.next_compact(Default::default()) {
            Ok(stream::CompactEvent::Block { symbols, .. }) => blocks.push(symbols),
            Ok(stream::CompactEvent::Done) => break,
            Err(_) => panic!("fixture error"),
        }
    }
    blocks
}
fn ns_cpu() -> u64 {
    unsafe extern "C" {
        fn clock_gettime(clock: i32, ts: *mut [i64; 2]) -> i32;
    }
    let mut t = [0i64; 2];
    // SAFETY: Linux x86-64 timespec is two i64 and the output is writable.
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t[0] as u64 * 1_000_000_000 + t[1] as u64
}
#[inline(never)]
fn call(bs: &[(Vec<u32>, u32)], reps: usize, test: bool) -> (u64, u64) {
    let k = Kernels::detect();
    let mut tt = bwt::TVector::new();
    let mut s = bwt::SegScratch::default();
    let mut out = Vec::new();
    let mut total = 0;
    let mut wall = 0;
    let mut cpu = 0;
    for _ in 0..reps {
        for (t, p) in opaque(bs) {
            tt.0.clone_from(t);
            let c = ns_cpu();
            let w = std::time::Instant::now();
            if test {
                bwt::ramp_walk(&mut tt, *p, &mut out, &mut s, k);
            } else {
                bwt::walk_back_room_with_kernels(&mut tt, *p, &mut out, &mut s, k);
            }
            opaque(&out);
            wall += w.elapsed().as_nanos() as u64;
            cpu += ns_cpu() - c;
            total += out.len();
        }
    }
    opaque(total);
    (cpu, wall)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let bs = load_dense(&data, args[2].parse().unwrap());
    let rounds = args[3].parse::<usize>().unwrap();
    let reps = args[4].parse::<usize>().unwrap();
    let k = Kernels::detect();
    let mut tables = Vec::new();
    let (mut sa, mut sb) = (bwt::SegScratch::default(), bwt::SegScratch::default());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut bytes = 0;
    for (i, q) in bs.iter().enumerate() {
        let (mut ll, mut x) = (Vec::new(), [0; 256]);
        mtf::mtf_compact(q, &mut ll, &mut x, k).unwrap();
        let mut t = bwt::TVector::new();
        assert!(bwt::build_lf(&ll, &x, &mut t));
        let keep = t.0.clone();
        bwt::walk_back_room_with_kernels(&mut t, q.orig_ptr, &mut a, &mut sa, k);
        assert_eq!(t.0, keep);
        bwt::ramp_walk(&mut t, q.orig_ptr, &mut b, &mut sb, k);
        assert_eq!(t.0, keep);
        if !cfg!(form = "floor") && a != b {
            panic!(
                "block {i} first mismatch {:?} lengths {} {}",
                a.iter().zip(&b).position(|(a, b)| a != b),
                a.len(),
                b.len()
            );
        }
        bytes += ll.len();
        tables.push((t.0, q.orig_ptr));
    }
    eprintln!(
        "{} blocks {bytes} rows, diagnostic only = {}",
        bs.len(),
        cfg!(form = "floor")
    );
    let mut seed = 783954127u64;
    for i in 0..=rounds {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        for j in 0u64..2 {
            let test = (seed ^ j) & 1 == 1;
            let (cpu, wall) = call(&tables, reps, test);
            println!("{i} {} {cpu} {wall}", if test { "test" } else { "stock" });
        }
    }
}
