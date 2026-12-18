use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<mibz2::bwt::OpenCells>::default();
    let mut tot = [0u64; 64];
    let mut idx = 0;
    let mut bytes = 0usize;
    println!(
        "block\tbytes\t{}",
        (0..64)
            .map(|i| format!("c{i}"))
            .collect::<Vec<_>>()
            .join("\t")
    );
    loop {
        match sc.next(Vec::new()).unwrap() {
            Event::Block { symbols: b, .. } => {
                let mut out = Vec::new();
                decode_block(&b, k, &mut s, &mut out).unwrap();
                let c = mibz2::icr3_census();
                if c[0] > 0 {
                    println!(
                        "{idx}\t{}\t{}",
                        out.len(),
                        c.iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join("\t")
                    );
                }
                for i in 0..64 {
                    tot[i] += c[i];
                }
                bytes += out.len();
                idx += 1;
            }
            Event::Done => break,
        }
    }
    eprintln!("blocks {idx} bytes {bytes}");
    println!(
        "total\t{bytes}\t{}",
        tot.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\t")
    );
}
