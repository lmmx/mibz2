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
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .unwrap()
        .split_ascii_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}
#[inline(never)]
fn call<F: Fn(&Compact, &mut Vec<u8>, &mut [u32; 256], Kernels) -> Result<usize, ErrorKind>>(
    f: F,
    bs: &[Compact],
    reps: usize,
) -> u64 {
    let k = Kernels::detect();
    let mut sum = 0;
    for _ in 0..reps {
        let mut ll = Vec::new();
        let mut counts = [0; 256];
        for b in opaque(bs) {
            sum += f(b, &mut ll, &mut counts, k).unwrap() as u64;
            opaque((&ll, &counts));
        }
    }
    sum
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let blocks = load_dense(&data, args[2].parse().unwrap());
    let rounds = args[3].parse::<usize>().unwrap();
    let reps = args[4].parse::<usize>().unwrap();
    let k = Kernels::detect();
    let (mut a, mut b, mut x, mut y) = (Vec::new(), Vec::new(), [0; 256], [0; 256]);
    let mut tot = 0;
    for (j, q) in blocks.iter().enumerate() {
        let r = mtf::mtf_compact(q, &mut a, &mut x, k);
        let s = mtf::bucket(q, &mut b, &mut y, k);
        assert_eq!(r, s);
        if a != b {
            let i = a.iter().zip(&b).position(|(u, v)| u != v).unwrap();
            panic!("block {j}, position {i}, {} vs {}", a[i], b[i]);
        }
        assert_eq!(x, y);
        tot += a.len() as u64;
    }
    eprintln!("{} blocks {tot} exact", blocks.len());
    let mut seed = 783954127u64;
    for i in 0..=rounds {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        for j in 0u64..2 {
            let test = (seed ^ j) & 1 == 1;
            let c = ns_cpu();
            let w = std::time::Instant::now();
            let value = if test {
                call(mtf::bucket, &blocks, reps)
            } else {
                call(mtf::mtf_compact, &blocks, reps)
            };
            let wall = w.elapsed().as_nanos();
            let cpu = ns_cpu() - c;
            assert_eq!(value, tot * reps as u64);
            println!("{i} {} {cpu} {wall}", if test { "test" } else { "stock" });
        }
    }
}
