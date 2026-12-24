use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;
fn ru() -> (f64, f64, i64) {
    unsafe {
        let mut r: [i64; 18] = [0; 18];
        extern "C" {
            fn getrusage(w: i32, r: *mut i64) -> i32;
        }
        getrusage(0, r.as_mut_ptr());
        (
            r[0] as f64 * 1e3 + r[1] as f64 / 1e3,
            r[2] as f64 * 1e3 + r[3] as f64 / 1e3,
            r[8],
        )
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let want = mibz2::decode(&d).unwrap();
    let mut kept = vec![1u8; want.len() + 64];
    let sh: Arc<[u8]> = d.clone().into();
    let _ = &sh;
    let names = ["fresh", "kept", "fused"];
    let mut t = vec![vec![]; 3];
    for r in 0..rounds + 1 {
        for j in 0..3 {
            let i = (j + r) % 3;
            let u0 = ru();
            let t0 = Instant::now();
            match i {
                0 => {
                    let (o, f) = mibz2::placed::contiguous::budget::decode_direct_within(
                        &d,
                        w,
                        usize::MAX,
                        usize::MAX,
                    )
                    .unwrap();
                    assert!(!f);
                    let e = t0.elapsed().as_secs_f64() * 1e3;
                    let u1 = ru();
                    if r == 0 {
                        assert!(o == want)
                    }
                    drop(o);
                    if r > 0 {
                        t[0].push((e, u1.0 - u0.0, u1.1 - u0.1, (u1.2 - u0.2) as f64))
                    }
                }
                1 => {
                    let n = mibz2::placed::contiguous::try_decode_into(&d, &mut kept, w).unwrap();
                    let e = t0.elapsed().as_secs_f64() * 1e3;
                    let u1 = ru();
                    if r == 0 {
                        assert!(kept[..n] == want[..])
                    }
                    if r > 0 {
                        t[1].push((e, u1.0 - u0.0, u1.1 - u0.1, (u1.2 - u0.2) as f64))
                    }
                }
                _ => {
                    let c = d.clone();
                    let t0 = Instant::now();
                    let mut rd = mibz2::BzReader::parallel_in_memory(c, w);
                    let mut n = 0;
                    loop {
                        let l = rd.fill_buf().unwrap().len();
                        if l == 0 {
                            break;
                        }
                        n += l;
                        rd.consume(l)
                    }
                    let e = t0.elapsed().as_secs_f64() * 1e3;
                    drop(rd);
                    let u1 = ru();
                    assert!(n == want.len());
                    if r > 0 {
                        t[2].push((e, u1.0 - u0.0, u1.1 - u0.1, (u1.2 - u0.2) as f64))
                    }
                }
            }
        }
    }
    if let Some(p) = a.get(4) {
        use std::io::Write;
        let mut f = std::fs::File::create(p).unwrap();
        writeln!(f, "round\tarm\tcall\tuser\tsys\tfaults").unwrap();
        for i in 0..rounds {
            for m in 0..3 {
                let q = t[m][i];
                writeln!(
                    f,
                    "{i}\t{}\t{:.3}\t{:.1}\t{:.1}\t{}",
                    names[m], q.0, q.1, q.2, q.3
                )
                .unwrap()
            }
        }
    }
    let med = |v: &Vec<(f64, f64, f64, f64)>, k: usize| {
        let mut x: Vec<f64> = v.iter().map(|q| [q.0, q.1, q.2, q.3][k]).collect();
        x.sort_by(|a, b| a.total_cmp(b));
        x[x.len() / 2]
    };
    for i in 0..3 {
        println!(
            "{:6} wall {:7.2} user {:7.1} sys {:6.1} flt {:6.0}",
            names[i],
            med(&t[i], 0),
            med(&t[i], 1),
            med(&t[i], 2),
            med(&t[i], 3)
        )
    }
}
