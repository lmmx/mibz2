use mibz2::placed::contiguous::*;
use std::sync::atomic::Ordering::Relaxed;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    let n: usize = a[3].parse().unwrap();
    let ms: Vec<u8> = a[4].split(',').map(|x| x.parse().unwrap()).collect();
    let want = mibz2::decode(&d).unwrap();
    // lengths, from the plans of a plain walk
    {
        use mibz2::{bits::Bits, block::*};
        let k = mibz2::Kernels::detect();
        let mut s: mibz2::Scratch = Default::default();
        let mut o = vec![];
        let mut bit = 32u64;
        let mut v = vec![];
        loop {
            let mut b = Bits::at(&d, bit);
            match read_item(&mut b, 9, vec![]).unwrap() {
                Item::Block(x) => {
                    o.clear();
                    mibz2::decode_block(&x, k, &mut s, &mut o).unwrap();
                    bit = b.bit_pos();
                    v.push(o.len())
                }
                Item::End(_) => {
                    bit = (b.bit_pos() + 7) / 8 * 8;
                    if bit / 8 + 4 >= d.len() as u64 {
                        break;
                    }
                    bit += 32
                }
            }
        }
        *LENS.lock().unwrap() = v;
    }
    let q = ms.len();
    let mut r: Vec<Vec<[f64; 11]>> = vec![vec![]; q];
    for i in 0..n + 1 {
        for j in 0..q {
            let m = (i + j) % q;
            MODE.store(ms[m], Relaxed);
            for s in &ST {
                s.store(0, Relaxed)
            }
            LOG.lock().unwrap().clear();
            let t = std::time::Instant::now();
            let (o, f) = budget::decode_direct_within(&d, w, usize::MAX, usize::MAX).unwrap();
            let e = t.elapsed().as_secs_f64() * 1e3;
            assert!(!f, "fell back {}", ms[m]);
            assert!(o == want);
            drop(o);
            let mut x = [0f64; 11];
            for z in 0..8 {
                x[z] = ST[z].load(Relaxed) as f64 / 1e6
            }
            x[8] = e;
            let l = LOG.lock().unwrap();
            x[9] = l.iter().map(|y| y.2 as f64 / 1e6).sum();
            x[10] = l
                .iter()
                .filter(|y| y.0 == 1)
                .map(|y| y.2 as f64 / 1e6)
                .sum();
            if i > 0 {
                r[m].push(x)
            }
        }
    }
    if let Some(p) = a.get(5) {
        use std::io::Write;
        let mut f = std::fs::File::create(p).unwrap();
        writeln!(
            f,
            "round\tarm\thuff\tfront\tinduce\twire\tedit\tchase\tspell\tcrc\tcall\tblocks\tfinish"
        )
        .unwrap();
        for i in 0..n {
            for m in 0..q {
                write!(f, "{i}\t{}", ms[m]).unwrap();
                for z in 0..11 {
                    write!(f, "\t{:.3}", r[m][i][z]).unwrap()
                }
                writeln!(f).unwrap()
            }
        }
    }
    let nm = [
        "huff", "front", "induce", "wire", "edit", "chase", "spell", "crc", "CALL", "busy",
        "finish",
    ];
    for m in 0..q {
        print!("m{} ", ms[m]);
        for z in 0..11 {
            let mut v: Vec<f64> = r[m].iter().map(|x| x[z]).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            print!("{}:{:.1} ", nm[z], v[n / 2])
        }
        for z in [8, 9] {
            let l: Vec<f64> = (0..n).map(|i| (r[m][i][z] / r[0][i][z]).ln()).collect();
            let mu = l.iter().sum::<f64>() / n as f64;
            let sd = (l.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / (n as f64 - 1.0)).sqrt()
                / (n as f64).sqrt();
            print!(
                "| {} {:.3} [{:.3},{:.3}] ",
                nm[z],
                mu.exp(),
                (mu - 2.05 * sd).exp(),
                (mu + 2.05 * sd).exp()
            )
        }
        println!()
    }
}
