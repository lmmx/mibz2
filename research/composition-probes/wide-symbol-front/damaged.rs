// dm FILE N: one damaged copy per seed; prints a digest line per route
fn h(b: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &c in b {
        h = (h ^ c as u64).wrapping_mul(0x100000001b3);
    }
    h
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let n: u64 = a[2].parse().unwrap();
    let s0: u64 = a[3].parse().unwrap();
    for s in s0..s0 + n {
        let mut x = s.wrapping_mul(0x9e3779b97f4a7c15) | 1;
        let mut r = || {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            x.wrapping_mul(0x2545f4914f6cdd1d)
        };
        let mut v = d.clone();
        match s % 4 {
            0 => {
                let l = (r() % (v.len() as u64)) as usize;
                v.truncate(l)
            }
            1 => {
                let k = (r() % 4000) as usize;
                v[k] ^= 1 << (r() % 8)
            }
            _ => {
                for _ in 0..1 + r() % 3 {
                    let k = (r() % (v.len() as u64)) as usize;
                    v[k] ^= 1 << (r() % 8)
                }
            }
        }
        let f = |r: Result<Vec<u8>, mibz2::Error>| match r {
            Ok(o) => format!("ok {} {:x}", o.len(), h(&o)),
            Err(e) => format!("{e:?}"),
        };
        let mut o = vec![0u8; 4 << 20];
        let g = mibz2::placed::contiguous::try_decode_into(&v, &mut o, 2).map(|n| h(&o[..n]));
        println!(
            "{s} | {} | {} | {g:?}",
            f(mibz2::decode(&v)),
            f(mibz2::decode_parallel(&v, 4))
        );
    }
}
