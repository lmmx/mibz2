// Exact checked pin only. In M the Vec contains just a count.
extern crate clean;
extern crate masks;
use std::{env, fs, hint::black_box, time::Instant};
unsafe extern "C" {
    fn request(m: i32, res: *mut u64);
}
macro_rules! make_scan {
    ($name:ident,$lib:ident) => {
        #[inline(never)]
        fn $name(input: &[u8], mask: bool) -> (usize, usize, u64) {
            use $lib::stream::{Event, Scanner, SliceSource};
            let mut sc = Scanner::new(SliceSource(input));
            let mut tmp = Vec::new();
            let mut n = 0;
            let mut b = 0;
            let mut h = 0_u64;
            while let Event::Block { symbols, end, .. } = sc.next(tmp).unwrap() {
                tmp = symbols.syms;
                black_box(&tmp);
                let k = if mask {
                    tmp[0] as usize | (tmp[1] as usize) << 16
                } else {
                    tmp.len()
                };
                n += k;
                b += 1;
                h = h.wrapping_mul(1000003) ^ end ^ (k as u64).rotate_left(42);
            }
            (n, b, h)
        }
    };
}
make_scan!(reference, clean);
make_scan!(fresh, masks);
fn check(input: &[u8], key: u8) {
    use clean::stream::{Event as A, Scanner as R, SliceSource as F};
    use masks::stream::{Event as B, Scanner as S, SliceSource as G};
    let mut m = [0; 8];
    unsafe { request(key as i32, m.as_mut_ptr()) };
    let mut r = R::new(F(input));
    let mut s = S::new(G(input));
    let (mut t, mut u) = (Vec::new(), Vec::new());
    while let A::Block {
        symbols: a, end: i, ..
    } = r.next(t).unwrap()
    {
        let B::Block {
            symbols: b, end: j, ..
        } = s.next(u).unwrap()
        else {
            panic!()
        };
        t = a.syms;
        u = b.syms;
        assert_eq!(i, j);
        assert_eq!(a.crc, b.crc);
        assert_eq!(a.eob, b.eob);
        assert_eq!(a.orig_ptr, b.orig_ptr);
        assert_eq!(a.seq_to_unseq, b.seq_to_unseq);
        assert_eq!(t, u);
    }
    assert!(!matches!(s.next(u).unwrap(), B::Block { .. }));
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let input = fs::read(&args[1]).unwrap().repeat(4);
    assert_eq!(input.len(), 4 * 11854933);
    let target = reference(&input, false);
    assert_eq!((target.0, target.1), (99917196, 1724));
    for key in args[2].bytes() {
        check(&input, key);
    }
    println!(
        "i arm wall_ns build_ns walk_ns alphabet_ns spell_ns widen_ns words receipts runs hash"
    );
    for (j, key) in args[3].bytes().enumerate() {
        let mut m = [0_u64; 8];
        unsafe { request(key as i32, m.as_mut_ptr()) };
        let t = Instant::now();
        let z = if key == b'N' {
            reference(&input, false)
        } else {
            fresh(&input, key == b'M')
        };
        let ns = t.elapsed().as_nanos();
        unsafe { request(0, m.as_mut_ptr()) };
        assert_eq!(z, target);
        println!(
            "{} {} {} {} {} {} {} {} {} {} {} {:x}",
            j, key as char, ns, m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], z.2
        );
    }
}
